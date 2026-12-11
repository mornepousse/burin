//! A stretch of a shape between two nodes, pulled sideways with the pointer.

use crate::project::shapes::points::Stretch;
use crate::ui::app::*;
use crate::ui::drawing::canvas::Camera2d;

/// How near the pointer must be to a stretch of line to take hold of it, in pixels on screen.
const STRETCH_REACH: f32 = 7.0;

/// The stretch of line of a chosen shape under `p`, to drag whole.
pub(in crate::ui::drawing) fn stretch_under(work: &Work, camera: &Camera2d, p: egui::Pos2) -> Option<Stretch> {
    Stretch::near(work.chosen_vectors(), camera.to_world(p), (STRETCH_REACH / camera.scale) as f64)
}
