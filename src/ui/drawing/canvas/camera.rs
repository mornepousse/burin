//! `Camera2d`: where the 2D view looks, and where a point of the sheet is on the screen.

use crate::geom::{Path, P};
use crate::ui::model::view3d::Projection;
use egui::{pos2, Pos2};

/// Where the 2D view looks: its zoom, its place on the sheet, and the window it shows it in.
///
/// Fitting, zooming and panning are in `zoom.rs`; what lies under a point of the screen, in `picking.rs`
/// and with the tools that ask.
pub(crate) struct Camera2d {
    /// Pixels to a job unit.
    pub scale: f32,
    /// Where the sheet's corner is on the screen.
    pub(super) origin: Pos2,
    /// The whole sheet is kept in sight as the window changes size.
    pub auto_fit: bool,
    /// The part of the window the sheet shows in.
    pub rect: egui::Rect,
    /// The 3D view the drawing is being worked on through (draw3d.rs), none in the 2D view.
    pub lens: Option<Projection>,
}

impl Default for Camera2d {
    fn default() -> Self {
        Camera2d { scale: 80.0, origin: pos2(0.0, 0.0), auto_fit: true, rect: egui::Rect::NOTHING, lens: None }
    }
}

impl Camera2d {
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

    /// Moves the view along by `dx` job units.
    pub(in crate::ui) fn shift_right(&mut self, dx: f64) {
        self.origin.x += dx as f32 * self.scale;
    }
}
