//! A text made into a code: its dark and light squares, its bars or its dots.

use super::drawing::Drawing;
use super::{bars, dots, health, hexagons, post, rows, shops, squares};
use super::{CodeError, CodeFamily, CodeKind, CodeLook, CodeOptions, CodeShapes, CodeSize};
use crate::geometry::geom::FARTHEST;

/// Far longer than the largest code holds: not worth reading.
const MOST_BYTES: usize = 10_000;

#[derive(Clone, Debug, PartialEq)]
pub struct Symbol {
    kind: CodeKind,
    pub(super) drawing: Drawing,
    readable: String,
}

impl Symbol {
    /// Makes the code, or says why the text can't be one.
    pub fn new(kind: CodeKind, text: &str, options: &CodeOptions) -> Result<Symbol, CodeError> {
        if text.trim().is_empty() {
            return Err(CodeError::Empty);
        }
        if text.len() > MOST_BYTES {
            return Err(CodeError::TooLong);
        }
        let (drawing, readable) = match kind.family() {
            CodeFamily::Square => squares::encoded(kind, text, options)?,
            CodeFamily::Shop => shops::encoded(kind, text, options)?,
            CodeFamily::Health => health::encoded(kind, text, options)?,
            CodeFamily::Post => post::encoded(kind, text)?,
            CodeFamily::Industry => bars::encoded(kind, text, options)?,
        };
        Ok(Symbol { kind, drawing, readable })
    }

    /// What is written under a bar code for people: the text with its check digit.
    pub fn readable(&self) -> &str {
        &self.readable
    }

    /// How many squares, or thinnest bars, the code is across, without its quiet zone.
    pub fn columns(&self) -> usize {
        self.drawing.cells().columns()
    }

    /// The side of one square, or the width of the thinnest bar, when the code is drawn so.
    pub fn module(&self, look: &CodeLook) -> f64 {
        match look.size {
            CodeSize::Module(module) => module,
            CodeSize::Width(width) => width / self.columns_around(look) as f64,
        }
    }

    /// How wide the whole code is when its squares, or its thinnest bars, are `module` wide.
    pub fn width_for_module(&self, module: f64, look: &CodeLook) -> f64 {
        self.columns_around(look) as f64 * module
    }

    /// How wide the squares, or the thinnest bars, must be for a flat tool to go through: a
    /// little more than this. Dots and hexagons must be wider than the tool.
    pub fn module_for_tool(&self, diameter: f64, look: &CodeLook) -> f64 {
        diameter / self.narrowest(look)
    }

    /// The outlines to cut.
    pub fn shapes(&self, look: &CodeLook) -> Result<CodeShapes, CodeError> {
        let module = self.module(look);
        let fits = |size: f64| size > 0.0 && size <= FARTHEST;
        if !fits(module) || self.kind.is_bars() && !fits(look.bar_height) {
            return Err(CodeError::Size);
        }
        let margins = self.margins(look);
        let mut shapes = match &self.drawing {
            Drawing::Rows(cells, heights) => rows::shapes(cells, heights, module, margins, look),
            Drawing::Dots(cells) => dots::shapes(cells, module, margins, look.inverted),
            Drawing::Hexagons(cells) => hexagons::shapes(cells, module, margins, look.inverted),
        };
        if !fits(shapes.width) || !fits(shapes.height) {
            return Err(CodeError::Size);
        }
        shapes.narrowest = shapes.narrowest.min(self.narrowest(look) * module);
        Ok(shapes)
    }

    /// The narrowest place across the code, in modules.
    fn narrowest(&self, look: &CodeLook) -> f64 {
        match &self.drawing {
            Drawing::Rows(..) => 1.0,
            Drawing::Dots(_) => dots::narrowest(look.inverted),
            Drawing::Hexagons(_) => hexagons::NARROWEST,
        }
    }

    /// The squares across, with the quiet zone and border.
    fn columns_around(&self, look: &CodeLook) -> usize {
        let [left, right, ..] = self.margins(look);
        self.columns() + left + right
    }

    /// The squares added on the left, right, below and above. Cut light parts need at least a
    /// border, or the dark squares at the edge would run out into the material around.
    fn margins(&self, look: &CodeLook) -> [usize; 4] {
        let quiet = if look.quiet_zone { self.kind.quiet_zone() } else { [0; 4] };
        quiet.map(|n| if look.inverted { n.max(1) } else { n })
    }
}
