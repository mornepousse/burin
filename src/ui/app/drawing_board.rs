//! `DrawingBoard`: the 2D view and what is done on it.

use super::{LeftForm, Tool2};
use crate::geom::{Path, P};
use crate::project::DrawKind;

/// The drawing: the 2D view, the tool in hand, the form open on its left, and what the view shows
/// over the shapes (rules, dimensions, guides, pictures, what is about to be made).
///
/// The shapes themselves are in the project (`Work`). A form that makes or changes shapes is opened
/// by putting it in `left`: there is one at a time.
pub(in crate::ui) struct DrawingBoard {
    /// The 2D view: where it looks, its grid, and what the pointer does and catches on.
    pub view2d: crate::ui::drawing::canvas::View2dState,
    /// The form open in the left panel.
    pub left: LeftForm,
    /// The tool in hand: what the pointer does on the drawing.
    pub tool: Tool2,
    /// The line tool: what is typed at the pointer, and the points pulled into bends.
    pub line_tool: crate::ui::drawing::linetool::LineTool,
    /// The pencil: the line being drawn and how it is kept.
    pub pencil: crate::ui::drawing::pencil::PencilState,
    /// The measure tool: what it measures and what it has been given.
    pub measure: crate::ui::drawing::measure::MeasureState,
    /// A value typed while dragging, made exact with Enter.
    pub typed: String,
    /// The shapes being trimmed as the pointer is dragged over them.
    pub trim_stroke: Option<crate::ui::drawing::canvas::TrimStroke>,
    /// The ends the last trim made: which shape, where, and what cut them.
    pub trim_ends: Vec<crate::project::constraints::TrimEnd>,
    /// The dimension being typed, and the one the right-click menu is about.
    pub dim: crate::ui::drawing::constraints::DimEdit,
    /// The guide the right-click menu is about.
    pub menu_guide: Option<usize>,
    /// The guide whose window is open.
    pub guide_form: Option<usize>,
    /// The shape a selection is being bent into, while its form is open.
    pub envelope: Option<crate::project::shapes::Envelope>,
    /// What the search for trouble in the shapes has found.
    pub issues: Vec<crate::project::shapes::Issue>,
    /// The drawing's rules: which are shown, pointed at or broken, and the shapes they fix.
    pub rules: crate::ui::drawing::constraints::RulesState,
    /// The texture lines the open Create Vector Texture form would make, kept while its settings
    /// and the shapes stay the same.
    pub wave_preview: Option<(String, Vec<Path>)>,
    /// An arrow key is moving the selection: one step of undo, and toolpaths wait for the end.
    pub nudging: bool,
    /// The pictures placed on the job: their pixels, and the one being traced.
    pub pictures: crate::ui::drawing::bitmap::PicturesState,
}

impl Default for DrawingBoard {
    fn default() -> Self {
        DrawingBoard {
            view2d: Default::default(),
            left: LeftForm::None,
            tool: Tool2::Select,
            line_tool: Default::default(),
            pencil: Default::default(),
            measure: Default::default(),
            typed: String::new(),
            trim_stroke: None,
            trim_ends: Vec::new(),
            dim: Default::default(),
            menu_guide: None,
            guide_form: None,
            envelope: None,
            issues: Vec::new(),
            rules: Default::default(),
            wave_preview: None,
            nudging: false,
            pictures: Default::default(),
        }
    }
}

impl DrawingBoard {
    /// Closes the form on the left, unless it is the job's, which stays.
    pub(in crate::ui) fn close_form(&mut self) {
        if !matches!(self.left, LeftForm::Job { .. }) {
            self.left = LeftForm::None;
        }
    }

    /// The points of the line being drawn, when a line tool is in hand.
    pub(in crate::ui) fn line_points(&self) -> Option<&Vec<P>> {
        match &self.left {
            LeftForm::Draw(f) if matches!(f.kind, DrawKind::Polyline | DrawKind::Curve) => Some(&f.points),
            _ => None,
        }
    }
}
