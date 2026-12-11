//! `View3d`: the 3D view itself.

use super::{Anim, CarveState, Quality3d};
use crate::ui::model::view3d::{Camera, SurfaceState};
use std::path::PathBuf;

/// The 3D view: where it looks from, its picture, and the carving shown in it. Part of `Model3d`,
/// whose tools shape what it shows.
#[derive(Default)]
pub(in crate::ui) struct View3d {
    /// Where the view looks from.
    pub cam: Camera,
    /// The 3D view's pictures: the last one, the one being made, and how long they take.
    pub surface: SurfaceState,
    /// The carving preview: the carved block, the animation and how it looks.
    pub carve: CarveState,
    /// Where to save the picture of the preview, once it is drawn.
    pub save_preview: Option<PathBuf>,
}

impl View3d {
    /// What the 3D view shows has changed: its picture is made again.
    pub(in crate::ui) fn bump_surface(&mut self) {
        self.surface.rev += 1;
    }

    /// Takes the carving preview away: the block is whole again.
    pub(in crate::ui) fn reset_preview(&mut self) {
        self.carve.sim = None;
        self.carve.undo = None;
        self.carve.floor = None;
        self.carve.anim = Anim::default();
        self.bump_surface();
    }

    /// Goes back to the block as it was before the last preview.
    pub(in crate::ui) fn undo_preview(&mut self) {
        self.carve.sim = self.carve.undo.take();
        self.carve.anim = Anim::default();
        self.bump_surface();
    }

    /// Chooses how much the 3D view may use, and remembers it for next time. A carve already made
    /// keeps its points until it's reset; only its picture changes.
    pub(in crate::ui) fn set_quality(&mut self, quality: Quality3d) {
        self.surface.quality = quality;
        crate::ui::settings::write("3d-quality.txt", quality.name());
    }
}
