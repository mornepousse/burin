//! `Model3d`: the 3D view and what is done in it.

use super::{View3d, Work};
use crate::ui::model::modeltools::ModelToolsState;
use crate::ui::model::replacebelow::ReplaceBelow;
use crate::ui::model::sculpt::Sculpt;
use crate::ui::model::shapeform::ShapeHandles;

/// The 3D view, and the tools that shape and sculpt the model in it. The model itself is in the
/// project (`Work`).
#[derive(Default)]
pub(in crate::ui) struct Model3d {
    /// The 3D view: where it looks from, its picture, the carving shown.
    pub view: View3d,
    /// The 3D model tools' windows, and what each was last set to.
    pub model_tools: ModelToolsState,
    /// Sculpting a component, while its form is open.
    pub sculpt: Option<Sculpt>,
    /// The handles of the component form on the model.
    pub shape_handles: ShapeHandles,
    /// The window that replaces what is under a height, while open.
    pub replace_below: Option<ReplaceBelow>,
}

impl Model3d {
    /// The components of the 3D model have changed: it is put together again when it is next needed,
    /// and what was carved from it goes.
    pub(in crate::ui) fn model_changed(&mut self, work: &mut Work) {
        work.model_dirty = true;
        self.view.carve.sim = None;
        work.dirty = true;
    }

    /// Puts the 3D model together again when its components have changed, or when the job no
    /// longer has the size or the units it was made for.
    pub(in crate::ui) fn refresh_model(&mut self, work: &mut Work) {
        let job = &work.doc.job;
        let stale = work.model.as_ref().is_some_and(|g| !g.covers(job.width(), job.height()));
        if !work.model_dirty && !stale {
            return;
        }
        work.model_dirty = false;
        work.doc.put_on_levels();
        // Coarser while one of its handles is dragged, to keep up with it.
        let points = work.doc.job.points();
        let held = self.shape_handles.held.is_some() || self.replace_below.as_ref().is_some_and(|r| r.is_held());
        work.model = work.doc.model().heights(if held { points.min(80_000) } else { points });
        self.view.bump_surface();
    }

    /// The highest point of the model now.
    pub(in crate::ui) fn top(&mut self, work: &mut Work) -> Option<f64> {
        self.refresh_model(work);
        work.model.as_ref().map(|m| m.max() as f64).filter(|t| *t > 0.0)
    }
}
