//! What the 2D view remembers between frames.

use super::Camera2d;
use crate::geom::{self, P};
use crate::project::snap::SnapHit;
use crate::ui::drawing::types::Drag;

/// The grid that follows the zoom has a step of at least this many pixels on the screen (up to
/// two and a half times it, at the next 1, 2, 5 step): the person found 16 too coarse.
const AUTO_GRID_PX: f64 = 8.0;

/// A set grid spacing wider than this many pixels on the screen is cut finer...
const CUT_FINER_PX: f64 = 40.0;

/// ...into the most of these parts that stay at least this many pixels apart.
const FINEST_CUT_PX: f64 = 8.0;

/// The parts a set grid spacing is cut into when zoomed in.
const GRID_CUTS: [f64; 12] = [2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0];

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
    /// The grid's fine and bold spacings at this zoom, in job units: the step the pointer snaps
    /// to, and the bold lines. A set spacing zoomed in until one step is wider than
    /// `CUT_FINER_PX` is cut in halves, fifths, tenths... as fine as stays `FINEST_CUT_PX` apart,
    /// so small shapes can still be drawn on it; its own lines are then the bold ones.
    pub(in crate::ui) fn grid_steps(&self) -> (f64, f64) {
        let scale = self.camera.scale as f64;
        if self.grid_spacing > 0.0 {
            let set = self.grid_spacing;
            if set * scale <= CUT_FINER_PX {
                return (set, set * 5.0);
            }
            let cut = GRID_CUTS.iter().take_while(|n| set / *n * scale >= FINEST_CUT_PX).last().copied().unwrap_or(1.0);
            return (set / cut, set);
        }
        let fine = zoom_grid_step(self.camera.scale);
        (fine, fine * 5.0)
    }

    /// The spacing the grid is drawn at: a set spacing, five times over as often as needed so the
    /// lines stay at least 6 pixels apart when zoomed out.
    pub(super) fn grid_drawn_steps(&self) -> (f64, f64) {
        let (mut fine, mut bold) = self.grid_steps();
        while fine * (self.camera.scale as f64) < 6.0 && fine > 0.0 {
            fine *= 5.0;
            bold = fine * 5.0;
        }
        (fine, bold)
    }
}

/// The step of the grid that follows the zoom at `scale` pixels to a job unit: `AUTO_GRID_PX` or a
/// little more on the screen.
pub(super) fn zoom_grid_step(scale: f32) -> f64 {
    geom::nice_step(AUTO_GRID_PX / (scale as f64).max(1e-6))
}
