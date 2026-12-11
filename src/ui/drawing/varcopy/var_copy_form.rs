//! The values of the open Copy with Variables window.

use crate::project::series::var_copies::VarCopies;

#[derive(Clone, Debug)]
pub(crate) struct VarCopyForm {
    pub copies: VarCopies,
    pub problem: Option<String>,
    /// How tall what is under the fields was when last shown.
    pub below: f32,
    /// Where the window was when last shown.
    pub place: Option<egui::Rect>,
}
