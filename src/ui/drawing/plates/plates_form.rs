//! The values of the open plates form.

use crate::project::series::plates::Plates;
use crate::project::Vector;

#[derive(Clone, Debug)]
pub(crate) struct PlatesForm {
    pub plates: Plates,
    pub equal_margins: bool,
    pub chosen_text: usize,
    pub problem: Option<String>,
}

impl PlatesForm {
    pub(super) fn new<'a>(design: impl Iterator<Item = &'a Vector>) -> Self {
        PlatesForm { plates: Plates::of(design), equal_margins: true, chosen_text: 0, problem: None }
    }
}
