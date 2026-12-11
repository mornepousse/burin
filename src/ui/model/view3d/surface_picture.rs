//! The shaded surface of the 3D view: orders its pictures, has them made away from the window and keeps them.

use super::camera::Camera;
use super::image_key::ImageKey;
use super::order::Order;
use super::projection::Projection;
use super::steps::Steps;
use super::surface_state::SurfaceJob;
use super::types::{BakedFor, Finished, Source, SurfaceCache, WholeSource};
use super::{KEY_LIGHT, MOST_QUICK_PIXELS};
use crate::model3d::relief::Grid;
use crate::ui::app::{App, Machined, Quality3d};
use egui::Rect;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{channel, TryRecvError};
use std::sync::Arc;

/// How long a slice of a picture made between frames may take, so a page with no threads keeps
/// answering while it sharpens: 12 ms leaves room in a 60-frame second for drawing the rest.
/// Burin's choice.
const PICTURE_SLICE_MS: f32 = 12.0;

/// The fewest pixels of the quick picture, however slow the computer is.
const FEWEST_QUICK_PIXELS: f32 = 60_000.0;
/// How long a quick picture may take, so that moving the view stays smooth.
const QUICK_PICTURE_MS: f32 = 22.0;

/// Where the main light comes from. Fixed on the job at the start; when it follows
/// the viewer, it turns with the view so it stays where it is at the starting view.
pub(super) fn key_light(cam: &Camera, follows_viewer: bool) -> [f32; 3] {
    if !follows_viewer {
        return KEY_LIGHT;
    }
    let a = Camera::iso().yaw - cam.yaw;
    let (s, c) = a.sin_cos();
    [KEY_LIGHT[0] * c - KEY_LIGHT[1] * s, KEY_LIGHT[0] * s + KEY_LIGHT[1] * c, KEY_LIGHT[2]]
}

impl App {
    /// Wood in the carve preview; the job's own appearance while modelling.
    pub(super) fn shown_material(&self) -> Option<usize> {
        if self.model3d.carve.sim.is_some() || matches!(self.machining.right, crate::ui::app::RightMode::Preview) {
            self.work.doc.job.preview_material
        } else {
            self.work.doc.job.material
        }
    }

    /// Whether the picture on the screen is the sharp one.
    #[cfg(test)]
    pub(crate) fn mesh_is_sharp(&self) -> bool {
        self.model3d.surface.mesh.as_ref().is_some_and(|m| m.key.fine)
    }

    /// What the surface should be made from now.
    /// The light that casts shadows, when shadow shading is on. While it follows the viewer, the
    /// shadows are worked out again for each view, so they come in a step behind the turning.
    fn shadow_light(&self) -> Option<[f32; 3]> {
        self.layout.shown.shadows.then(|| key_light(&self.model3d.cam, self.layout.shown.light_follows_viewer))
    }

    fn wanted_baked(&self, key: &ImageKey) -> (BakedFor, f32) {
        let carved = self.model3d.carve.sim.is_some();
        let model = if carved { None } else { self.work.model.as_ref() };
        let top = model.map_or(0.0, |g| self.work.doc.machine.model_top(self.work.doc.job.thickness, g.max() as f64) as f32);
        // While the tool is moving there's a new surface at every frame: a smaller one will do.
        let small = self.model3d.carve.anim.playing && carved;
        let shadows = self.shadow_light().map(|l| l.map(f32::to_bits));
        ((self.model3d.surface.rev, key.size, carved, top.to_bits(), small, key.quality == Quality3d::Light, shadows), top)
    }

    /// Everything a picture needs, with the surface and wood kept if they haven't changed.
    pub(super) fn order(&self, proj: &Projection, rect: Rect, key: ImageKey) -> Order {
        let job = &self.work.doc.job;
        let (baked_for, top) = self.wanted_baked(&key);
        let picture = self.board_picture(self.shown_material());
        let wood_for = (self.shown_material(), key.size, picture.map(|p| p.key()));
        let old = self.model3d.surface.mesh.as_ref();
        let source = match old.filter(|c| c.baked_for == baked_for) {
            Some(c) => Source::Ready(c.baked.clone()),
            None => match (&self.model3d.carve.sim, &self.work.model) {
                (Some(s), _) if baked_for.4 => Source::Small(s.grid.clone()),
                (Some(s), _) if baked_for.5 => Source::Whole(Box::new(WholeSource::Grid(s.grid.clone()))),
                (Some(s), _) => Source::Whole(Box::new(WholeSource::Carved(s.clone()))),
                (None, Some(g)) => Source::Whole(Box::new(WholeSource::Grid(g.clone()))),
                (None, None) => Source::Whole(Box::new(WholeSource::Grid(Grid::new(job.width, job.height, 16, 0.0)))),
            },
        };
        Order {
            baked_for,
            source,
            top,
            thick: job.thickness as f32,
            w: job.width as f32,
            h: job.height as f32,
            wood_for,
            wood: old.filter(|c| c.wood_for == wood_for).and_then(|c| c.wood.clone()),
            picture: picture.cloned(),
            // Only when it shows: on a fine carve this is many millions of cells.
            tags: (self.model3d.carve.sim.is_some() && self.model3d.carve.machined != Machined::Material)
                .then(|| self.model3d.carve.tag.clone()),
            proj: *proj,
            rect,
            solid: job.solid.map(|v| v as f32),
            fill: self.model3d.carve.fill.map(|v| v as f32),
            palette: self.work.doc.toolpaths.iter().map(|t| t.color.map(|v| v as f32)).collect(),
            machined: self.model3d.carve.machined,
            quick_pixels: self.model3d.surface.quick_pixels,
            layers: job.layers.clone(),
            light: key_light(&self.model3d.cam, self.layout.shown.light_follows_viewer),
            shadow_light: self.shadow_light(),
            // The plane lies at the model's zero; over a carving there's no model to show it against.
            plane: (self.layout.shown.modeling_plane && self.model3d.carve.sim.is_none() && self.work.model.is_some()).then_some(-top),
            key,
        }
    }

    fn keep_picture(&mut self, ctx: &egui::Context, done: Finished) {
        if done.key.fine {
            self.model3d.surface.picture_seconds = Some(done.seconds);
            if let Some(started) = self.model3d.surface.preview_started.filter(|_| !self.model3d.carve.anim.playing) {
                self.model3d.surface.preview_seconds = Some(started.elapsed().as_secs_f32());
                self.model3d.surface.preview_started = None;
            }
        }
        let old = self.model3d.surface.mesh.take();
        let texture = match old {
            Some(mut c) => {
                c.texture.set(done.picture, egui::TextureOptions::LINEAR);
                c.texture
            }
            None => ctx.load_texture("surface", done.picture, egui::TextureOptions::LINEAR),
        };
        self.model3d.surface.mesh = Some(SurfaceCache {
            key: done.key,
            baked_for: done.baked_for,
            baked: done.baked,
            wood_for: done.wood_for,
            wood: done.wood,
            texture,
        });
    }

    /// Takes in the picture made away from the window, if it's ready.
    fn poll_surface(&mut self, ctx: &egui::Context) {
        let Some(job) = &mut self.model3d.surface.job else { return };
        if let Some(steps) = job.steps.as_mut() {
            if steps.step(PICTURE_SLICE_MS) {
                // Done: the last picture is in the channel, and nothing more will come.
                job.steps = None;
            } else {
                ctx.request_repaint();
            }
        }
        let job = &*job;
        let mut ended = false;
        let mut latest = None;
        loop {
            match job.pictures.try_recv() {
                Ok(done) => latest = Some(done),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    ended = true;
                    break;
                }
            }
        }
        if ended {
            self.model3d.surface.job = None;
        }
        if let Some(done) = latest {
            self.keep_picture(ctx, done);
        }
    }

    /// Moving the view: a picture right now from the surface already made, small enough to keep up.
    fn quick_picture(&mut self, ctx: &egui::Context, proj: &Projection, rect: Rect, key: ImageKey) {
        self.model3d.surface.job = None;
        let started = crate::platform::Instant::now();
        let mut order = self.order(proj, rect, key);
        if let Some(c) = &self.model3d.surface.mesh {
            // Even if it's still only the small copy: the sharp one comes when the view stops.
            order.source = Source::Ready(c.baked.clone());
            order.baked_for = c.baked_for;
        }
        let stop = AtomicBool::new(false);
        let mut got = None;
        order.run(&stop, &mut |done| got = Some(done));
        if let Some(done) = got {
            self.keep_picture(ctx, done);
        }
        // Next time as big as can be done in time.
        let took = started.elapsed().as_secs_f32() * 1000.0;
        if self.model3d.surface.in_background {
            self.model3d.surface.quick_pixels = (self.model3d.surface.quick_pixels * (QUICK_PICTURE_MS / took.max(1.0)).clamp(0.6, 1.25))
                .clamp(FEWEST_QUICK_PIXELS, MOST_QUICK_PIXELS);
        }
    }

    /// Orders a picture, away from the window unless the tests want it at once.
    fn order_surface(&mut self, ctx: &egui::Context, proj: &Projection, rect: Rect, key: ImageKey) {
        if let Some(job) = &self.model3d.surface.job {
            // Already on its way, or the tool is cutting: the latest wins when the last is done.
            if job.key == key || self.model3d.carve.anim.playing {
                return;
            }
        }
        let cutting = self.model3d.carve.anim.playing && self.model3d.surface.in_background;
        if cutting && self.model3d.surface.next_cut.is_some_and(|t| crate::platform::Instant::now() < t) {
            return;
        }
        self.model3d.surface.job = None;
        let before = crate::platform::Instant::now();
        let order = self.order(proj, rect, key.clone());
        // Copying a big carve is done on the window's time, so it may only take a share of it.
        self.model3d.surface.next_cut = cutting.then(|| crate::platform::Instant::now() + before.elapsed() * 4);
        let stop = Arc::new(AtomicBool::new(false));
        if !self.model3d.surface.in_background {
            let mut last = None;
            order.run(&stop, &mut |done| last = Some(done));
            if let Some(done) = last {
                self.keep_picture(ctx, done);
            }
            return;
        }
        let (send, pictures) = channel();
        if self.model3d.surface.sliced {
            let steps = Steps::new(order, send);
            self.model3d.surface.job =
                Some(SurfaceJob { started: crate::platform::Instant::now(), key, stop, pictures, steps: Some(Box::new(steps)) });
            ctx.request_repaint();
            return;
        }
        let (worker_stop, repaint) = (stop.clone(), ctx.clone());
        crate::platform::spawn(move || {
            order.run(&worker_stop, &mut |done| {
                let _ = send.send(done);
                repaint.request_repaint();
            });
            repaint.request_repaint();
        });
        self.model3d.surface.job = Some(SurfaceJob { started: crate::platform::Instant::now(), key, stop, pictures, steps: None });
    }

    /// Has the picture the view needs made, if the one showing is not it.
    pub(super) fn update_picture(&mut self, ui: &mut egui::Ui, response: &egui::Response, proj: &Projection, rect: Rect) {
        // Quick while the view moves or the tool cuts, then one sharp picture.
        let moving = response.dragged() || ui.input(|i| i.smooth_scroll_delta != egui::Vec2::ZERO) || self.model3d.carve.anim.playing;
        let key = self.image_key(rect, ui.ctx().pixels_per_point(), !moving);
        self.poll_surface(ui.ctx());
        if self.model3d.surface.mesh.as_ref().is_none_or(|m| m.key != key) {
            // Only the view moved, and there's a surface: a quick picture at once. All else takes
            // its time away from the window, which goes on showing the last picture meanwhile.
            let (wanted, _) = self.wanted_baked(&key);
            let same_surface = self.model3d.surface.mesh.as_ref().is_some_and(|m| {
                m.baked_for.0 == wanted.0
                    && m.baked_for.1 == wanted.1
                    && m.baked_for.2 == wanted.2
                    && m.baked_for.3 == wanted.3
                    && m.baked_for.5 == wanted.5
            });
            if moving && !self.model3d.carve.anim.playing && same_surface && self.model3d.surface.in_background {
                self.quick_picture(ui.ctx(), proj, rect, key);
            } else {
                self.order_surface(ui.ctx(), proj, rect, key);
            }
        }
        if self.model3d.surface.job.is_some() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(40));
        }
        if moving {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(120));
        }
    }
}
