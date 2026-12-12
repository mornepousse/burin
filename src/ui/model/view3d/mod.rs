//! The 3D view: draws the material, the model or the carve result as a shaded surface.

use crate::ui::app::App;
use egui::{Rect, Sense};
use painting::{paint_backdrop, paint_stock_marks};

mod baked;
mod camera;
mod image_key;
mod order;
mod painting;
mod pointer;
mod projection;
mod scene;
mod steps;
mod surface_picture;
mod surface_state;
#[cfg(test)]
mod tests;
mod types;
mod wood_table;

pub use camera::Camera;
pub use projection::Projection;
pub(crate) use surface_state::{SurfaceJob, SurfaceState};
pub(crate) use types::SurfaceCache;

/// The most pixels of the quick picture; fewer on a computer that can't keep up.
const MOST_QUICK_PIXELS: f32 = 1_200_000.0;

/// Main light, from the viewer's side so the walls they look at are lit, and a weak one
/// from the other side so nothing goes black (`render3d::FILL_LIGHT`).
const KEY_LIGHT: [f32; 3] = [-0.46, -0.38, 0.8];

/// The Light Follows Viewer command: the number its menu entry goes by.
pub(crate) const LIGHT_FOLLOWS_VIEWER_COMMAND: u32 = 32889;
/// The Use Shadow Shading command: the number its menu entry goes by.
pub(crate) const SHADOW_SHADING_COMMAND: u32 = 33698;

/// Multi-Sided View: flips a flag of the job's sides, offered
/// only when there are two sides, and turned on by Preview All Sides at its end.
pub(crate) const MULTI_SIDED_COMMAND: u32 = 33839;

/// The Draw Modeling Plane command: the number its menu entry goes by.
pub(crate) const MODELING_PLANE_COMMAND: u32 = 33188;

impl App {
    pub(crate) fn view_3d(&mut self, ui: &mut egui::Ui, rect: Rect) {
        self.model3d.refresh_model(&mut self.work);
        self.model3d.view.cam.flat = self.layout.shown.flat;
        let response = ui.allocate_rect(rect, Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        paint_backdrop(&self.layout, &painter, rect);
        self.view_input(ui, &response, rect);

        let job = self.work.doc.job.clone();
        let proj = Projection::new(self.model3d.view.cam, rect, job.width(), job.height());
        self.model3d.remove_loose_piece(&mut self.work.notices, &response, &proj);
        // Quick while the view moves or the tool cuts, then one sharp picture.
        let moving = response.dragged() || ui.input(|i| i.smooth_scroll_delta != egui::Vec2::ZERO) || self.model3d.view.carve.anim.playing;
        let key = self.image_key(rect, ui.ctx().pixels_per_point(), !moving);
        self.model3d.view.update_picture(&self.work, &self.layout, ui.ctx(), &proj, moving, key);
        self.model3d.view.paint_picture(&painter, rect);
        paint_stock_marks(&self.layout, self.drawing.view2d.grid, &painter, &proj, &job);
        self.model3d.view.paint_toolpaths_3d(&self.work.doc, &self.layout.shown, &painter, &proj, rect);
        self.model3d.view.paint_tool_3d(&self.work, &self.layout, &painter, &proj, &job);

        self.paint_drawing_in_3d(ui, &painter, rect, proj);
        let busy = self.model3d.sculpt.is_some() || self.model3d.replace_below.is_some();
        if busy || response.contains_pointer() || response.dragged() {
            self.paint_live_help(&painter, rect);
        }
        self.model3d.paint_shape_handles(&self.work, &self.layout, &painter, &proj);
        self.model3d.paint_plane(&self.work, &painter, &proj);
        self.model3d.view.view_controls(&mut self.layout, ui, rect);
    }
}
