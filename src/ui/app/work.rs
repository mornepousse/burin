//! `Work`: the project being worked on.

use super::{Notices, Selection};
use crate::model3d::relief::Grid;
use crate::project::{Doc, History};
use std::path::PathBuf;

/// The project being worked on: the project itself, the steps to undo and redo, the file it was
/// opened from, and its 3D model put together.
///
/// Most of the program is handed a `&mut Work`, so it must stay small: it knows no other part of the
/// window and nothing of egui. What belongs to one window, one view or one tool goes in the object
/// of that window (`DrawingBoard`, `Machining`...), never here.
#[derive(Default)]
pub(in crate::ui) struct Work {
    /// The project: shapes, sheets, toolpaths.
    pub doc: Doc,
    /// The steps Undo can go back, the last one last.
    pub undo: History,
    /// The steps undone, that Redo can do again.
    pub redo: History,
    /// The file the project was opened from or last saved to; none for one never saved.
    pub path: Option<PathBuf>,
    /// Changed since it was last saved.
    pub dirty: bool,
    /// The 3D model, put together from the project's components; none until it is needed.
    pub model: Option<Grid>,
    /// The components have changed since `model` was put together.
    pub model_dirty: bool,
    /// What is chosen in the project.
    pub selection: Selection,
    /// What Burin has to say.
    pub notices: Notices,
}

impl Work {
    /// Keeps the project as it is now as a step of undo. Called before a change, never after.
    pub(in crate::ui) fn checkpoint(&mut self) {
        self.undo.keep(&mut self.doc);
        self.redo.clear();
        self.dirty = true;
    }

    /// Something in this project that a reopened file wouldn't have.
    pub(in crate::ui) fn has_unsaved_work(&self) -> bool {
        let d = &self.doc;
        self.dirty && !(d.vectors.is_empty() && d.toolpaths.is_empty() && d.components.is_empty() && d.bitmaps.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Work` is the project, what is chosen in it and what there is to say, and nothing else. It goes
    /// nearly everywhere: with more in it, everything could change everything again. This stops
    /// compiling when a field is added; the field belongs in another object of `App`.
    #[test]
    fn work_holds_the_project_the_selection_and_the_notices_only() {
        let Work { doc: _, undo: _, redo: _, path: _, dirty: _, model: _, model_dirty: _, selection, notices } = Work::default();
        let Selection {
            shapes: _,
            toolpath: _,
            component: _,
            handles_on: _,
            picked_nodes: _,
            adjust_piece: _,
            rotate_centres: _,
            keep_rotate_centre: _,
        } = selection;
        let Notices { status: _, message: _ } = notices;
    }
}
