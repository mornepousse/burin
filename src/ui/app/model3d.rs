//! `Model3d`: the 3D view and what is done in it.

use super::{Anim, CarveState, Quality3d, Work};
use std::path::PathBuf;

/// The 3D view: where it looks from, the picture it shows, the tools that shape and sculpt the model,
/// and the preview of the carving. The model itself is in the project (`Work`).
#[derive(Default)]
pub(in crate::ui) struct Model3d {
    /// Where the view looks from.
    pub cam: crate::ui::model::view3d::Camera,
    /// The 3D view's pictures: the last one, the one being made, and how long they take.
    pub surface: crate::ui::model::view3d::SurfaceState,
    /// The 3D model tools' windows, and what each was last set to.
    pub model_tools: crate::ui::model::modeltools::ModelToolsState,
    /// Sculpting a component, while its form is open.
    pub sculpt: Option<crate::ui::model::sculpt::Sculpt>,
    /// The handles of the component form on the model.
    pub shape_handles: crate::ui::model::shapeform::ShapeHandles,
    /// The window that replaces what is under a height, while open.
    pub replace_below: Option<crate::ui::model::replacebelow::ReplaceBelow>,
    /// The carving preview: the carved block, the animation and how it looks.
    pub carve: CarveState,
    /// Where to save the picture of the preview, once it is drawn.
    pub save_preview: Option<PathBuf>,
}

impl Model3d {
    /// What the 3D view shows has changed: its picture is made again.
    pub(in crate::ui) fn bump_surface(&mut self) {
        self.surface.rev += 1;
    }

    /// The components of the 3D model have changed: it is put together again when it is next needed,
    /// and what was carved from it goes.
    pub(in crate::ui) fn model_changed(&mut self, work: &mut Work) {
        work.model_dirty = true;
        self.carve.sim = None;
        work.dirty = true;
    }

    /// Puts the 3D model together again when its components have changed.
    pub(in crate::ui) fn refresh_model(&mut self, work: &mut Work) {
        if !work.model_dirty {
            return;
        }
        work.model_dirty = false;
        work.doc.put_on_levels();
        // Coarser while one of its handles is dragged, to keep up with it.
        let points = work.doc.job.points();
        let held = self.shape_handles.held.is_some() || self.replace_below.as_ref().is_some_and(|r| r.is_held());
        work.model = work.doc.model().heights(if held { points.min(80_000) } else { points });
        self.bump_surface();
    }

    /// The highest point of the model now.
    pub(in crate::ui) fn top(&mut self, work: &mut Work) -> Option<f64> {
        self.refresh_model(work);
        work.model.as_ref().map(|m| m.max() as f64).filter(|t| *t > 0.0)
    }

    /// Takes the carving preview away: the block is whole again.
    pub(in crate::ui) fn reset_preview(&mut self) {
        self.carve.sim = None;
        self.carve.undo = None;
        self.carve.floor = None;
        self.carve.anim = Anim::default();
        self.bump_surface();
    }

    /// Goes back to the block as it was before the last preview.
    pub(in crate::ui) fn undo_preview(&mut self) {
        self.carve.sim = self.carve.undo.take();
        self.carve.anim = Anim::default();
        self.bump_surface();
    }

    /// Chooses how much the 3D view may use, and remembers it for next time. A carve already made
    /// keeps its points until it's reset; only its picture changes.
    pub(in crate::ui) fn set_quality(&mut self, quality: Quality3d) {
        self.surface.quality = quality;
        crate::ui::settings::write("3d-quality.txt", quality.name());
    }
}
