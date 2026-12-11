//! What the program remembers about the drawing's rules between frames.

use super::DimEdit;
use crate::project::Elem;

/// The drawing's rules: which are shown, pointed at or broken, the shapes they fix, and the dimension being typed.
pub(crate) struct RulesState {
    pub picks: Vec<Elem>,
    pub hover_elem: Option<Elem>,
    /// The rule under the pointer, on the sheet or in the list.
    pub hover: Option<usize>,
    pub selected: Option<usize>,
    /// Why the last rule wasn't added.
    pub note: Option<String>,
    pub shown: bool,
    pub conflict: bool,
    pub(super) failed_print: Option<u64>,
    pub defined: std::collections::HashMap<u64, bool>,
    pub(super) defined_print: Option<u64>,
    /// The dimension being typed, and the one the right-click menu is about.
    pub dim: DimEdit,
    /// The window listing the drawing's rules is open.
    pub open: bool,
}

impl Default for RulesState {
    fn default() -> Self {
        RulesState {
            picks: Vec::new(),
            hover_elem: None,
            hover: None,
            selected: None,
            note: None,
            shown: true,
            conflict: false,
            failed_print: None,
            defined: std::collections::HashMap::new(),
            defined_print: None,
            dim: DimEdit::default(),
            open: false,
        }
    }
}
