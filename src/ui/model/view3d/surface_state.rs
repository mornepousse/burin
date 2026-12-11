//! What the 3D view keeps between frames: the picture shown, the work kept, and the picture being made.

use super::image_key::ImageKey;
use super::steps::Steps;
use super::types::Finished;
use crate::ui::app::Quality3d;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::Arc;

/// The 3D view's pictures: the last one, the one being made, and how long they take.
pub(crate) struct SurfaceState {
    pub mesh: Option<crate::ui::model::view3d::SurfaceCache>,
    /// The 3D picture being made away from the window.
    pub job: Option<crate::ui::model::view3d::SurfaceJob>,
    /// The tests and the screenshot option want each picture at once.
    pub in_background: bool,
    /// Pictures are made a slice at a time between frames instead of on a thread: in a browser,
    /// which has no threads.
    pub sliced: bool,
    pub quality: Quality3d,
    /// How long the last sharp picture took, and the last preview from its start to that picture.
    pub picture_seconds: Option<f32>,
    pub preview_seconds: Option<f32>,
    pub preview_started: Option<crate::platform::Instant>,
    /// While the tool cuts: not before this, so copying the carve can't take up the window's time.
    pub(super) next_cut: Option<crate::platform::Instant>,
    /// How big the quick picture is, to suit how fast this computer is.
    pub(super) quick_pixels: f32,
    pub rev: u64,
    pub ornament: Option<egui::TextureHandle>,
}

impl Default for SurfaceState {
    fn default() -> Self {
        SurfaceState {
            mesh: None,
            job: None,
            in_background: !cfg!(test),
            sliced: crate::platform::WEB,
            quality: crate::ui::app::load_quality(),
            picture_seconds: None,
            preview_seconds: None,
            preview_started: None,
            next_cut: None,
            // A browser has one thread for everything, so it starts smaller and grows if it keeps up.
            quick_pixels: if cfg!(test) {
                crate::ui::model::view3d::MOST_QUICK_PIXELS
            } else if crate::platform::WEB {
                100_000.0
            } else {
                400_000.0
            },
            rev: 1,
            ornament: None,
        }
    }
}

impl SurfaceState {
    /// Whether the picture on the screen is the sharp one.
    #[cfg(test)]
    pub(crate) fn is_sharp(&self) -> bool {
        self.mesh.as_ref().is_some_and(|m| m.key.fine)
    }
}

/// A picture being made away from the window, which keeps showing the last one until it is ready.
pub(crate) struct SurfaceJob {
    pub(super) started: crate::platform::Instant,
    pub(super) key: ImageKey,
    pub(super) stop: Arc<AtomicBool>,
    pub(super) pictures: Receiver<Finished>,
    /// In a browser, which has no threads: the picture made a slice at a time between frames.
    pub(super) steps: Option<Box<Steps>>,
}

impl Drop for SurfaceJob {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
