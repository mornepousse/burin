//! What a page's drawing draws with, kept beside it in the file: forms, pictures and layers.

use crate::import::Budget;
use std::rc::Rc;

/// What a page's drawing draws with, kept beside it in the file. Resources looked through the
/// first time take what is read from `work`; nothing is found once it is spent.
pub(in crate::import::pdfin) trait Document {
    /// What `Do` draws, by its name among the resources given.
    fn found(&self, name: &[u8], resources: &Rc<[u8]>, work: &mut Budget) -> Option<Found>;
    /// Whether the layer of this name is hidden.
    fn hidden(&self, name: &[u8], resources: &Rc<[u8]>, work: &mut Budget) -> bool;
}

/// What `Do` draws.
pub(in crate::import::pdfin) enum Found {
    /// A form: its content (unpacked once however often it is drawn), its matrix, and its own
    /// resources.
    Form(Rc<[u8]>, [f64; 6], Rc<[u8]>),
    Picture,
    /// Something on a hidden layer.
    Hidden,
}

/// PostScript keeps nothing beside its drawing.
pub(in crate::import::pdfin) struct NoDocument;

impl Document for NoDocument {
    fn found(&self, _: &[u8], _: &Rc<[u8]>, _: &mut Budget) -> Option<Found> {
        None
    }
    fn hidden(&self, _: &[u8], _: &Rc<[u8]>, _: &mut Budget) -> bool {
        false
    }
}
