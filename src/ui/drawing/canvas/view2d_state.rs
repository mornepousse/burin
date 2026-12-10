//! What the 2D view remembers between frames.

use crate::geom::P;

/// The 2D view: where it looks, its grid, and what the pointer does and catches on.
pub(crate) struct View2dState {
    /// The pointer catches on what is drawn.
    pub snap_shapes: bool,
    /// Alt is held: nothing catches for now.
    pub snap_held_off: bool,
    pub snap_hit: std::cell::Cell<Option<crate::ui::drawing::snap::SnapHit>>,
    pub scale: f32,
    pub origin: egui::Pos2,
    pub auto_fit: bool,
    pub rect: egui::Rect,
    pub snap: bool,
    /// The grid's spacing in job units, as a project file can set it; 0 follows the zoom.
    pub grid_spacing: f64,
    pub grid: bool,
    pub drag: crate::ui::drawing::types::Drag,
    pub cursor: Option<P>,
    pub guides_locked: bool,
    /// The 3D view the drawing is being worked on through (draw3d.rs), none in the 2D view.
    pub lens: Option<crate::ui::model::view3d::Projection>,
    /// A drag in the 3D view is the drawing's, rather than turning the view.
    pub lens_held: bool,
}

impl Default for View2dState {
    fn default() -> Self {
        View2dState {
            snap_shapes: true,
            snap_held_off: false,
            snap_hit: std::cell::Cell::new(None),
            scale: 80.0,
            origin: egui::pos2(0.0, 0.0),
            auto_fit: true,
            rect: egui::Rect::NOTHING,
            snap: false,
            grid_spacing: 0.0,
            grid: false,
            drag: crate::ui::drawing::types::Drag::None,
            cursor: None,
            guides_locked: false,
            lens: None,
            lens_held: false,
        }
    }
}
