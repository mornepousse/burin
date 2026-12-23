//! `Work`: the project being worked on.

use super::{Notices, Selection};
use crate::geom::{self, Path, P};
use crate::model3d::relief::Grid;
use crate::project::{Doc, History, Vector};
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

/// The shapes chosen, in the project they belong to.
impl Work {
    /// The shapes chosen, in the drawing's order.
    pub(in crate::ui) fn chosen_vectors(&self) -> impl Iterator<Item = &Vector> + Clone {
        let chosen = self.selection.chosen();
        self.doc.vectors.iter().filter(move |v| chosen.has(v.id()))
    }

    pub(in crate::ui) fn selected_paths(&self) -> Vec<Path> {
        self.chosen_vectors().flat_map(|v| v.paths.iter().cloned()).collect()
    }

    pub(in crate::ui) fn selected_bbox(&self) -> Option<(P, P)> {
        geom::bbox(self.chosen_vectors().flat_map(|v| v.paths.iter()))
    }

    /// Chooses every shape that shows and isn't locked.
    pub(in crate::ui) fn select_all(&mut self) {
        self.selection.shapes = self.doc.vectors.iter().filter(|v| self.doc.sight().can_pick(v)).map(|v| v.id()).collect();
    }

    /// Copies of `items` made exactly where they are (a paste, an Alt-drag), as one step of undo:
    /// they become the selection, with their handles showing, ready to be moved or sized.
    pub(in crate::ui) fn add_copies_in_place(&mut self, items: Vec<Vector>) {
        self.checkpoint();
        self.selection.shapes = self.doc.paste_copies(items);
        self.selection.handles_on = Some(self.selection.shapes.clone());
    }

    pub(in crate::ui) fn delete_selected(&mut self) {
        if self.selection.shapes.is_empty() {
            return;
        }
        self.checkpoint();
        let sel = std::mem::take(&mut self.selection.shapes);
        self.doc.vectors.retain(|v| !sel.contains(&v.id()));
    }

    /// Turns, mirrors, stretches or moves the chosen shapes: each stays what it was drawn as.
    pub(in crate::ui) fn map_selected(&mut self, f: impl Fn(P) -> P) {
        self.doc.vectors.place(&self.selection.shapes, f);
    }

    /// What moves when the selection does: the rest of its pieces too, unless adjusting within one.
    pub(in crate::ui) fn moving_ids(&self) -> Vec<u64> {
        if self.selection.adjust_piece {
            self.selection.shapes.clone()
        } else {
            self.doc.vectors.with_their_pieces(&self.selection.shapes)
        }
    }

    /// The box of what moves when the selection does.
    pub(in crate::ui) fn moving_bbox(&self) -> Option<(P, P)> {
        let ids: std::collections::HashSet<u64> = self.moving_ids().into_iter().collect();
        geom::bbox(self.doc.vectors.iter().filter(|v| ids.contains(&v.id())).flat_map(|v| v.paths.iter()))
    }

    /// The rules on shapes just turned by `degrees` turn with them (see `turn_rules`).
    pub(in crate::ui) fn turn_rules_of(&mut self, ids: &[u64], degrees: f64) {
        let dropped = crate::project::constraints::turn_rules(&mut self.doc, ids, degrees);
        if dropped > 0 {
            self.notices.status = tn!(
                dropped,
                "{} up or across rule no longer meant anything once turned, and was removed.",
                "{} up or across rules no longer meant anything once turned, and were removed.",
                dropped
            );
        }
    }

    /// Reshapes what moves when the selection does: for what turns or flips a piece as one.
    pub(in crate::ui) fn map_moving(&mut self, f: impl Fn(P) -> P) {
        let moving = self.moving_ids();
        let keep = std::mem::replace(&mut self.selection.shapes, moving);
        self.map_selected(f);
        self.selection.shapes = keep;
    }

    /// The layer all the selected shapes are on, when they share one.
    pub(in crate::ui) fn shared_layer(&self) -> Option<usize> {
        let mut found = self.chosen_vectors().map(|v| v.layer);
        let first = found.next();
        first.filter(|f| found.all(|l| l == *f))
    }

    /// Puts the selected shapes on layer `l`. The caller makes the undo step.
    pub(in crate::ui) fn put_selected_on_layer(&mut self, l: usize) {
        let ids = &self.selection.shapes;
        for v in self.doc.vectors.iter_mut().filter(|v| ids.contains(&v.id())) {
            v.layer = l;
        }
        self.dirty = true;
    }

    pub(in crate::ui) fn translate_selected(&mut self, dx: f64, dy: f64) {
        let ids = self.moving_ids();
        self.doc.vectors.translate(&ids, dx, dy);
        // Its rotation centre goes along with it.
        let key = self.selection.centre_key();
        if let Some(c) = self.selection.rotate_centres.get_mut(&key) {
            *c = [c[0] + dx, c[1] + dy];
        }
    }

    /// What the selection turns about: the middle of what moves with it, unless it has been moved.
    pub(in crate::ui) fn rotation_centre(&self) -> Option<P> {
        if let Some(c) = self.selection.rotate_centres.get(&self.selection.centre_key()) {
            return Some(*c);
        }
        let (lo, hi) = self.moving_bbox()?;
        Some([(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0])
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
