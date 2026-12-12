//! What a picture of the 3D view was made for: when any of it changes, a new one is due.

use crate::model3d::layers::BoardLayers;
use crate::model3d::render3d::Camera;
use crate::project::pictures::BoardKey;
use crate::ui::app::{App, Machined, Quality3d};
use crate::ui::model::boardpicture::board_picture;
use egui::Rect;

/// What the finished picture depends on.
#[derive(Clone, PartialEq)]
pub(super) struct ImageKey {
    pub(super) rev: u64,
    pub(super) cam: Camera,
    pub(super) rect: Rect,
    pub(super) pixels_per_point: f32,
    pub(super) size: [f64; 3],
    pub(super) material: Option<usize>,
    pub(super) picture: BoardKey,
    pub(super) solid: [u8; 3],
    pub(super) layers: BoardLayers,
    pub(super) machined: Machined,
    pub(super) fill: [u8; 3],
    pub(super) colours: Vec<[u8; 3]>,
    pub(super) fine: bool,
    pub(super) quality: Quality3d,
    pub(super) shadows: bool,
    pub light_follows: bool,
    pub(super) plane: bool,
}

impl App {
    /// What the picture must show now.
    pub(super) fn image_key(&self, rect: Rect, pixels_per_point: f32, fine: bool) -> ImageKey {
        let job = &self.work.doc.job;
        ImageKey {
            rev: self.model3d.view.surface.rev,
            cam: self.model3d.view.cam,
            rect,
            pixels_per_point,
            size: [job.width(), job.height(), job.thickness()],
            material: self.machining.shown_material(&self.work, &self.model3d.view.carve),
            picture: board_picture(&self.work.doc.job, self.machining.shown_material(&self.work, &self.model3d.view.carve))
                .map(|p| p.key()),
            solid: job.solid,
            layers: job.layers.clone(),
            machined: self.model3d.view.carve.machined,
            fill: self.model3d.view.carve.fill,
            colours: self.work.doc.toolpaths.iter().map(|t| t.color).collect(),
            fine,
            quality: self.model3d.view.surface.quality,
            shadows: self.layout.shown.shadows,
            light_follows: self.layout.shown.light_follows_viewer,
            plane: self.layout.shown.modeling_plane,
        }
    }
}
