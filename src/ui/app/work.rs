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
