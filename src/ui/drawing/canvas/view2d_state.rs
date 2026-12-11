//! What the 2D view remembers between frames.

use crate::geom::{self, Path, P};
use crate::ui::drawing::snap::SnapHit;
use crate::ui::drawing::types::Drag;
use crate::ui::model::view3d::Projection;
use egui::{pos2, Pos2};

/// The 2D view: where it looks, its grid, and what the pointer does and catches on.
///
/// What it does is spread by subject over this folder and `snap/`: an `impl View2dState` in each file.
pub(crate) struct View2dState {
    /// The pointer catches on what is drawn.
    pub snap_shapes: bool,
    /// Alt is held: nothing catches for now.
    pub snap_held_off: bool,
    pub snap_hit: std::cell::Cell<Option<SnapHit>>,
    pub scale: f32,
    pub origin: egui::Pos2,
    pub auto_fit: bool,
    pub rect: egui::Rect,
    pub snap: bool,
    /// The grid's spacing in job units, as a project file can set it; 0 follows the zoom.
    pub grid_spacing: f64,
    pub grid: bool,
    pub drag: Drag,
    pub cursor: Option<P>,
    /// The guide lines show, and the pointer catches on them.
    pub guides_shown: bool,
    pub guides_locked: bool,
    /// The pictures placed on the job show.
    pub pictures_shown: bool,
    /// The 3D view the drawing is being worked on through (draw3d.rs), none in the 2D view.
    pub lens: Option<Projection>,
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
            drag: Drag::None,
            cursor: None,
            guides_shown: true,
            guides_locked: false,
            pictures_shown: true,
            lens: None,
            lens_held: false,
        }
    }
}

impl View2dState {
    /// Where a point of the sheet is on the screen.
    pub(in crate::ui) fn to_screen(&self, p: P) -> Pos2 {
        if let Some(lens) = &self.lens {
            return lens.project(p[0] as f32, p[1] as f32, 0.0);
        }
        pos2(self.origin.x + p[0] as f32 * self.scale, self.origin.y - p[1] as f32 * self.scale)
    }

    /// A path's points on the screen, less those that fall on the same spot as the one before.
    pub(super) fn on_screen(&self, path: &Path) -> Vec<Pos2> {
        let mut out: Vec<Pos2> = Vec::with_capacity(path.pts.len());
        let last = path.pts.len().saturating_sub(1);
        for (k, q) in path.pts.iter().enumerate() {
            let at = self.to_screen(*q);
            if k == last || out.last().is_none_or(|o| (o.x - at.x).abs() > 0.4 || (o.y - at.y).abs() > 0.4) {
                out.push(at);
            }
        }
        out
    }

    /// Where a point of the screen is on the sheet.
    pub(in crate::ui::drawing) fn to_world(&self, p: Pos2) -> P {
        if let Some(lens) = &self.lens {
            return lens.unproject(p);
        }
        [((p.x - self.origin.x) / self.scale) as f64, ((self.origin.y - p.y) / self.scale) as f64]
    }

    /// The grid's fine and bold spacings at this zoom, in job units.
    pub(in crate::ui) fn grid_steps(&self) -> (f64, f64) {
        if self.grid_spacing > 0.0 {
            return (self.grid_spacing, self.grid_spacing * 5.0);
        }
        let fine = geom::nice_step(16.0 / self.scale as f64);
        (fine, fine * 5.0)
    }

    /// The spacing the grid is drawn at: a set spacing, five times over as often as needed so the
    /// lines stay at least 6 pixels apart when zoomed out.
    pub(super) fn grid_drawn_steps(&self) -> (f64, f64) {
        let (mut fine, _) = self.grid_steps();
        while fine * (self.scale as f64) < 6.0 && fine > 0.0 {
            fine *= 5.0;
        }
        (fine, fine * 5.0)
    }
}
