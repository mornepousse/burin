//! `ShapeWindows`: the windows about shapes.

use crate::ui::clipart::ClipartState;

/// The windows about shapes that open over the drawing, and the clipart tab: copies with variables,
/// plates from data, codes, spelling, fonts that are missing, fitting curves, the variables. A window
/// with `Option` in its type is open when it holds something.
#[derive(Default)]
pub(in crate::ui) struct ShapeWindows {
    /// The Copy with Variables window, while open.
    pub var_copy: Option<crate::ui::drawing::varcopy::VarCopyForm>,
    /// The variables' window, while open.
    pub variables_form: Option<crate::ui::variables::VariablesForm>,
    /// The Plates from Data window, when open.
    pub plates: Option<crate::ui::drawing::plates::PlatesForm>,
    /// The Missing Fonts window, while open.
    pub missing_fonts: Option<crate::ui::drawing::missingfonts::MissingFonts>,
    /// The Fit Curves window.
    pub curve_fit: crate::ui::drawing::curvefit::CurveFitState,
    /// The codes: their list, their pictures.
    pub codes: crate::ui::drawing::codes::CodesState,
    /// The spelling of the text being set.
    pub spelling: crate::ui::drawing::spellcheck::Spelling,
    /// The clipart tab: its folders, and what is in the one chosen.
    pub clipart: ClipartState,
}
