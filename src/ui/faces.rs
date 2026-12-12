//! The two faces of a job turned over: copying from one to the other, and 3D shapes that are on
//! one face only.

use crate::i18n::tr;
use crate::model3d::relief::Grid;
use crate::ui::app::{Model3d, Work};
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

/// Change flip direction: the bottom side's shapes are drawn as seen once the block is turned
/// over, so turning it the other way puts each of them half a turn round the job's middle,
/// keeping it over the same spot of the material.
pub(in crate::ui) fn change_flip_direction(work: &mut Work) {
    work.checkpoint();
    let (w, h) = (work.doc.job.width(), work.doc.job.height());
    for v in work.doc.vectors.iter_mut().filter(|v| v.face == 1) {
        v.each_mut(&mut |v| {
            v.place(&|p| [w - p[0], h - p[1]]);
        });
    }
    work.doc.job.flip_around_y = !work.doc.job.flip_around_y;
    work.dirty = true;
}

/// Makes one side of a two-sided job the one worked on: only
/// its shapes and toolpaths show, and what's drawn or made goes on it.
pub(in crate::ui) fn set_active_face(work: &mut Work, model3d: &mut Model3d, face: u8) {
    if !work.doc.job.two_sided || work.doc.active_face == face {
        return;
    }
    work.doc.active_face = face;
    if work.doc.components.iter().any(|c| c.face.is_some()) {
        work.model_dirty = true;
        work.selection.component =
            work.selection.component.filter(|i| work.doc.components.get(*i).is_some_and(|c| work.doc.side().has_component(c)));
    }
    work.selection.shapes.clear();
    work.selection.handles_on = None;
    work.selection.toolpath = None;
    model3d.view.carve.sim = None;
    model3d.view.carve.floor = None;
    work.notices.status =
        if face == 0 { crate::i18n::tr("Working on the top side.") } else { crate::i18n::tr("Working on the bottom side.") }.into();
}

/// Swaps the two faces of a two-sided job: what's drawn and cut on the top goes to the bottom,
/// and the other way round, on every two-sided sheet. Each face is drawn as seen from its own
/// side, so nothing moves on the screen but the side it's on.
pub(in crate::ui) fn swap_faces(work: &mut Work, model3d: &mut Model3d) {
    if !work.doc.job.two_sided {
        return;
    }
    work.checkpoint();
    let sheets: Vec<bool> = (0..work.doc.sheets().count()).map(|k| work.doc.sheets().job(k).two_sided).collect();
    let swaps = |sheet: u8| sheets.get(sheet as usize).copied().unwrap_or(false);
    for v in work.doc.vectors.iter_mut().filter(|v| swaps(v.sheet)) {
        v.each_mut(&mut |v| v.face = 1 - v.face.min(1));
    }
    for t in work.doc.toolpaths.iter_mut().filter(|t| swaps(t.sheet)) {
        t.face = 1 - t.face.min(1);
    }
    for c in &mut work.doc.components {
        c.face = c.face.map(|f| 1 - f.min(1));
    }
    work.model_dirty = true;
    work.selection.shapes.clear();
    work.selection.handles_on = None;
    work.selection.toolpath = None;
    model3d.view.carve.sim = None;
    model3d.view.carve.floor = None;
    work.dirty = true;
    work.notices.status = crate::i18n::tr("The two faces have been swapped.").into();
}

/// What toolpaths need of the model, face by face.
pub(super) fn face_models(work: &Work, tasks: &[Task], finish: &Finish) -> FaceModels {
    let mut out = FaceModels { here: work.model.clone(), other: None, there: Vec::new() };
    let doc = &work.doc;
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
pub(super) fn copy_to_other_face(work: &mut Work) {
    if !work.doc.job.two_sided || work.selection.shapes.is_empty() {
        return;
    }
    work.checkpoint();
    let (face, count) = (1 - work.doc.active_face.min(1), work.chosen_vectors().count());
    work.doc.copy_to_other_face(&work.selection.shapes);
    work.dirty = true;
    work.notices.status = if face == 0 {
        tn!(count, "{} shape copied to the top face.", "{} shapes copied to the top face.", count)
    } else {
        tn!(count, "{} shape copied to the bottom face.", "{} shapes copied to the bottom face.", count)
    };
}

/// Copies a 3D shape to the other face, right through the material from where it is. Each of
/// the two then is on its own face only.
pub(super) fn copy_component_to_other_face(work: &mut Work, i: usize) {
    if !work.doc.job.two_sided || i >= work.doc.components.len() {
        return;
    }
    work.checkpoint();
    let name = work.doc.copy_component_to_other_face(i);
    work.notices.status =
        if work.doc.active_face.min(1) == 1 { tf!("{} copied to the top face.", name) } else { tf!("{} copied to the bottom face.", name) };
    work.model_dirty = true;
    work.dirty = true;
}

/// Puts a 3D shape on the face worked on only, or on both.
pub(super) fn put_component_on_face(work: &mut Work, i: usize, only_here: bool) {
    work.checkpoint();
    let face = work.doc.active_face.min(1);
    if let Some(c) = work.doc.components.get_mut(i) {
        c.face = only_here.then_some(face);
    }
    work.model_dirty = true;
    work.dirty = true;
    work.notices.status =
        if only_here { tr("This 3D shape is now on this face only.") } else { tr("This 3D shape is now on both faces.") }.into();
}
