//! What the program remembers about the drawing's rules between frames.

use crate::geom::P;

/// The drawing's rules: which are shown, pointed at or broken, and the shapes they fix.
pub(crate) struct RulesState {
    pub picks: Vec<crate::ui::drawing::types::Elem>,
    pub hover_elem: Option<crate::ui::drawing::types::Elem>,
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
    /// The window listing the drawing's rules is open.
    pub open: bool,
    pub new_fillet: Option<(u64, P, P)>,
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
            open: false,
            new_fillet: None,
        }
    }
}
