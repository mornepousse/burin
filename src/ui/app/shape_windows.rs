//! `ShapeWindows`: the windows about shapes.

use crate::ui::clipart::ClipartState;
use crate::ui::drawing::box_maker::BoxForm;
use crate::ui::drawing::codes::CodesState;
use crate::ui::drawing::curvefit::CurveFitState;
use crate::ui::drawing::keys::KeyForm;
use crate::ui::drawing::makers::MakersState;
use crate::ui::drawing::missingfonts::MissingFonts;
use crate::ui::drawing::plates::PlatesForm;
use crate::ui::drawing::spellcheck::Spelling;
use crate::ui::drawing::varcopy::VarCopyForm;
use crate::ui::variables::VariablesForm;

/// The windows about shapes that open over the drawing, and the clipart and Make tabs: copies with
/// variables, plates from data, codes, spelling, fonts that are missing, fitting curves, the
/// variables. A window with `Option` in its type is open when it holds something.
#[derive(Default)]
pub(in crate::ui) struct ShapeWindows {
    /// The Copy with Variables window, while open.
    pub var_copy: Option<VarCopyForm>,
    /// The variables' window, while open.
    pub variables_form: Option<VariablesForm>,
    /// The Plates from Data window, when open.
    pub plates: Option<PlatesForm>,
    /// The Box Maker window, while open.
    pub box_maker: Option<BoxForm>,
    /// The Make tab: the model chosen, its values, the pieces they make.
    pub makers: MakersState,
    /// The Butterfly Keys window, while open.
    pub keys: Option<KeyForm>,
    /// The Missing Fonts window, while open.
    pub missing_fonts: Option<MissingFonts>,
    /// The Fit Curves window.
    pub curve_fit: CurveFitState,
    /// The codes: their list, their pictures.
    pub codes: CodesState,
    /// The spelling of the text being set.
    pub spelling: Spelling,
    /// The clipart tab: its folders, and what is in the one chosen.
    pub clipart: ClipartState,
}
