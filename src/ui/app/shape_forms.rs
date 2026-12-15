//! `ShapeForms`: what the forms that make and change shapes remember.

use crate::project::{DrawForm, DrawKind};

/// What the forms that make and change shapes remember from one time to the next, and the card shown
/// beside the selection. The form that is open now is `DrawingBoard::left`.
pub(in crate::ui) struct ShapeForms {
    /// The last drawing form opened, which Space opens again.
    pub last_draw: Option<DrawKind>,
    /// Each kind of shape's form as last left: its sizes and choices come back the next time (the
    /// person: what is kept for circles, for every shape).
    pub draw_memory: Vec<(crate::project::Units, DrawForm)>,
    /// Radius or Diameter, as last chosen in a circle's form: kept from one circle to the next
    /// (the person's report).
    pub circle_use_dia: bool,
    /// A form's Apply that takes a while (an offset): frames left to show "working" before it runs,
    /// so the window says so first (the web version can't draw while it works).
    pub busy_apply: Option<u8>,
    /// The text on a curve whose change, still going on, is already a step of undo.
    pub curve_text_kept: Option<u64>,
    /// The selection's card: an edit is under way (one step to undo).
    pub inspector_editing: bool,
    /// The selection's card: width and height go together.
    pub inspector_keep_ratio: bool,
    /// For the screen of known states: the text form's font list opens at once.
    pub open_font_list: Option<String>,
}

impl Default for ShapeForms {
    fn default() -> Self {
        ShapeForms {
            last_draw: None,
            draw_memory: Vec::new(),
            circle_use_dia: false,
            busy_apply: None,
            curve_text_kept: None,
            inspector_editing: false,
            inspector_keep_ratio: true,
            open_font_list: None,
        }
    }
}
