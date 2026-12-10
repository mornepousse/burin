//! `Code`: all that a code is made from, so that it can be drawn again from another text or in
//! another size.

use super::{CodeError, CodeKind, CodeLook, CodeOptions, CodeShapes, CodeSize, Symbol};
use crate::formula::{placeholders, DATA_MARK};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Code {
    pub kind: CodeKind,
    pub text: String,
    #[serde(default)]
    pub options: CodeOptions,
    pub look: CodeLook,
}

impl Code {
    /// A code of this kind and text, so wide.
    pub fn new(kind: CodeKind, text: &str, width: f64) -> Code {
        Code { kind, text: text.into(), options: CodeOptions::default(), look: CodeLook::wide(width) }
    }

    pub fn symbol(&self) -> Result<Symbol, CodeError> {
        Symbol::new(self.kind, &self.text, &self.options)
    }

    /// The outlines to cut. With `{a}` or `##column##` still to fill in, and so no code of this
    /// kind yet, those of another text that is one.
    pub fn shapes(&self) -> Result<CodeShapes, CodeError> {
        match self.symbol() {
            Err(_) if self.has_marks() => Symbol::new(self.kind, self.kind.sample(), &self.options)?.shapes(&self.look),
            made => made?.shapes(&self.look),
        }
    }

    /// Whether its text holds `{a}` or `##column##`, to be filled in for each copy.
    pub fn has_marks(&self) -> bool {
        let holds = |open, close| !placeholders(&self.text, open, close).is_empty();
        holds("{", "}") || holds(DATA_MARK, DATA_MARK)
    }

    /// The same code `x` times as wide and its bars `y` times as tall.
    #[must_use]
    pub fn resized(&self, [x, y]: [f64; 2]) -> Code {
        let size = match self.look.size {
            CodeSize::Width(width) => CodeSize::Width(width * x),
            CodeSize::Module(module) => CodeSize::Module(module * x),
        };
        let look = CodeLook { size, bar_height: self.look.bar_height * y, ..self.look };
        Code { look, ..self.clone() }
    }

    /// The same code of another text.
    #[must_use]
    pub fn with_text(&self, text: String) -> Code {
        Code { text, ..self.clone() }
    }
}
