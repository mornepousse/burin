//! The two faces of a job turned over: copying from one to the other, and 3D shapes that are on
//! one face only.

use crate::i18n::tr;
use crate::model3d::relief::Grid;
use crate::ui::app::App;
use crate::ui::toolpaths::recalc::{Finish, Task};

/// The model's heights for toolpaths being worked out: the face worked on's, and the other's when
/// some of the toolpaths are on it and it isn't the same.
#[derive(Default)]
pub(super) struct FaceModels {
    here: Option<Grid>,
    other: Option<Grid>,
    /// The toolpaths on the other face, by their place in the list.
    there: Vec<usize>,
}

impl FaceModels {
    pub(super) fn of(&self, at: usize) -> Option<&Grid> {
        if self.there.contains(&at) {
            self.other.as_ref()
        } else {
            self.here.as_ref()
        }
    }
}

impl App {
    /// What toolpaths need of the model, face by face.
    pub(super) fn face_models(&self, tasks: &[Task], finish: &Finish) -> FaceModels {
        let mut out = FaceModels { here: self.work.model.clone(), other: None, there: Vec::new() };
        let doc = &self.work.doc;
        let apart = doc.job.two_sided && doc.components.iter().any(|c| c.face.is_some());
        if apart && matches!(finish, Finish::All { .. }) {
            let on_other = |at: &usize| doc.toolpaths.get(*at).is_some_and(|t| t.face != doc.active_face);
            out.there = tasks.iter().map(|(at, _)| *at).filter(on_other).collect();
            if !out.there.is_empty() {
                out.other = doc.model().on_face(1 - doc.active_face.min(1)).heights(doc.job.points());
            }
        }
        out
    }

    /// Copies the chosen shapes to the other face of a two-sided job, right through the material
    /// from where they are: seen from that side they are the other way round.
    pub(super) fn copy_to_other_face(&mut self) {
        if !self.work.doc.job.two_sided || self.work.selection.shapes.is_empty() {
            return;
        }
        self.work.checkpoint();
        let (face, count) = (1 - self.work.doc.active_face.min(1), self.work.chosen_vectors().count());
        self.work.doc.copy_to_other_face(&self.work.selection.shapes);
        self.work.dirty = true;
        self.work.notices.status = if face == 0 {
            tn!(count, "{} shape copied to the top face.", "{} shapes copied to the top face.", count)
        } else {
            tn!(count, "{} shape copied to the bottom face.", "{} shapes copied to the bottom face.", count)
        };
    }

    /// Copies a 3D shape to the other face, right through the material from where it is. Each of
    /// the two then is on its own face only.
    pub(super) fn copy_component_to_other_face(&mut self, i: usize) {
        if !self.work.doc.job.two_sided || i >= self.work.doc.components.len() {
            return;
        }
        self.work.checkpoint();
        let name = self.work.doc.copy_component_to_other_face(i);
        self.work.notices.status = if self.work.doc.active_face.min(1) == 1 {
            tf!("{} copied to the top face.", name)
        } else {
            tf!("{} copied to the bottom face.", name)
        };
        self.work.model_dirty = true;
        self.work.dirty = true;
    }

    /// Puts a 3D shape on the face worked on only, or on both.
    pub(super) fn put_component_on_face(&mut self, i: usize, only_here: bool) {
        self.work.checkpoint();
        let face = self.work.doc.active_face.min(1);
        if let Some(c) = self.work.doc.components.get_mut(i) {
            c.face = only_here.then_some(face);
        }
        self.work.model_dirty = true;
        self.work.dirty = true;
        self.work.notices.status =
            if only_here { tr("This 3D shape is now on this face only.") } else { tr("This 3D shape is now on both faces.") }.into();
    }
}
