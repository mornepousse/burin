//! What the 2D view remembers between frames.

use super::Camera2d;
use crate::geom::{self, P};
use crate::ui::drawing::snap::SnapHit;
use crate::ui::drawing::types::Drag;

/// The 2D view: where it looks, its grid, and what the pointer does and catches on.
///
/// What it does is spread by subject over this folder and `snap/`: an `impl View2dState` in each file.
pub(crate) struct View2dState {
    /// Where it looks: from the sheet to the screen and back.
    pub camera: Camera2d,
    /// The pointer catches on what is drawn.
    pub snap_shapes: bool,
    /// Alt is held: nothing catches for now.
    pub snap_held_off: bool,
    pub(in crate::ui::drawing) snap_hit: std::cell::Cell<Option<SnapHit>>,
    pub snap: bool,
    /// The grid's spacing in job units, as a project file can set it; 0 follows the zoom.
    pub grid_spacing: f64,
    pub grid: bool,
    pub drag: Drag,
    /// A value typed while dragging, or where a line's next point goes; Enter makes it so.
    pub typed: String,
    /// An arrow key is moving the selection: one step of undo, and toolpaths wait for the end.
    pub nudging: bool,
    pub cursor: Option<P>,
    /// The guide lines show, and the pointer catches on them.
    pub guides_shown: bool,
    pub guides_locked: bool,
    /// The pictures placed on the job show.
    pub pictures_shown: bool,
    /// A drag in the 3D view is the drawing's, rather than turning the view.
    pub lens_held: bool,
}

impl Default for View2dState {
    fn default() -> Self {
        View2dState {
            camera: Default::default(),
            snap_shapes: true,
            snap_held_off: false,
            snap_hit: std::cell::Cell::new(None),
            snap: false,
            grid_spacing: 0.0,
            grid: false,
            drag: Drag::None,
            typed: String::new(),
            nudging: false,
            cursor: None,
            guides_shown: true,
            guides_locked: false,
            pictures_shown: true,
            lens_held: false,
        }
    }
}

impl View2dState {
    /// The grid's fine and bold spacings at this zoom, in job units.
    pub(in crate::ui) fn grid_steps(&self) -> (f64, f64) {
        if self.grid_spacing > 0.0 {
            return (self.grid_spacing, self.grid_spacing * 5.0);
        }
        let fine = geom::nice_step(16.0 / self.camera.scale as f64);
        (fine, fine * 5.0)
    }

    /// The spacing the grid is drawn at: a set spacing, five times over as often as needed so the
    /// lines stay at least 6 pixels apart when zoomed out.
    pub(super) fn grid_drawn_steps(&self) -> (f64, f64) {
        let (mut fine, _) = self.grid_steps();
        while fine * (self.camera.scale as f64) < 6.0 && fine > 0.0 {
            fine *= 5.0;
        }
        (fine, fine * 5.0)
    }
}
