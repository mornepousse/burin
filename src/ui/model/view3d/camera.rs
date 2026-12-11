//! The camera of the 3D view: where it looks from.

use egui::vec2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub yaw: f32,
    /// 0 looks straight down.
    pub tilt: f32,
    pub zoom: f32,
    pub pan: egui::Vec2,
    /// Without perspective: what's far is as big as what's near.
    pub flat: bool,
}

impl Camera {
    pub(in crate::ui::model) fn iso() -> Self {
        Camera { yaw: (-26f32).to_radians(), tilt: 30f32.to_radians(), zoom: 1.0, pan: vec2(0.0, 0.0), flat: false }
    }
    pub fn look(yaw: f32, tilt: f32) -> Self {
        Camera { yaw: yaw.to_radians(), tilt: tilt.to_radians(), zoom: 1.0, pan: egui::Vec2::ZERO, flat: false }
    }
}

impl Default for Camera {
    fn default() -> Self {
        Camera::iso()
    }
}
