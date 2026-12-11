//! `Model3d`: the 3D view and what is done in it.

use super::CarveState;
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
