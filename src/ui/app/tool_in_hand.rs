//! `ToolInHand`: the tool in hand, and the form open on the left.

use super::{LeftForm, Tool2};
use crate::geom::{Path, P};
use crate::project::DrawKind;
use crate::ui::drawing::linetool::LineTool;

/// What the person is doing on the drawing: the tool the pointer is, and the form open on the left
/// while a shape is made or changed. There is one form at a time.
///
/// What a form or a tool does is with it, under `drawing/`: an `impl ToolInHand` in each file.
pub(in crate::ui) struct ToolInHand {
    /// The tool in hand: what the pointer does on the drawing.
    pub tool: Tool2,
    /// The form open in the left panel.
    pub form: LeftForm,
    /// The line tool: what is typed at the pointer, and the points pulled into bends.
    pub line_tool: LineTool,
    /// The texture lines the open Create Vector Texture form would make, kept while its settings
    /// and the shapes stay the same.
    pub wave_preview: Option<(String, Vec<Path>)>,
    /// Each transform's form as last left, with the unit it was in: its values come back the
    /// next time, in a job of that unit.
    pub xform_memory: Vec<(crate::project::Units, super::XformForm)>,
}

impl Default for ToolInHand {
    fn default() -> Self {
        ToolInHand {
            tool: Tool2::Select,
            form: LeftForm::None,
            line_tool: Default::default(),
            wave_preview: None,
            xform_memory: Vec::new(),
        }
    }
}

impl ToolInHand {
    /// Closes the form on the left, unless it is the job's, which stays.
    pub(in crate::ui) fn close_form(&mut self) {
        if !matches!(self.form, LeftForm::Job { .. }) {
            self.form = LeftForm::None;
        }
    }
}

impl LeftForm {
    /// The points of the line being drawn, when a line tool is in hand.
    pub(in crate::ui) fn line_points(&self) -> Option<&Vec<P>> {
        match self {
            LeftForm::Draw(f) if matches!(f.kind, DrawKind::Polyline | DrawKind::Curve) => Some(&f.points),
            _ => None,
        }
    }

    /// A turned shape is worked on in its own box rather than one that stands straight.
    pub(in crate::ui) fn wants_own_box(&self) -> bool {
        matches!(self, LeftForm::Xform(f) if f.own_box)
    }
}
