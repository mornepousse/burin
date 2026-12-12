//! The shaded surface of the 3D view: orders its pictures, has them made away from the window and keeps them.

use super::image_key::ImageKey;
use super::order::Order;
use super::steps::Steps;
use super::surface_state::SurfaceJob;
use super::types::{BakedFor, Finished, Source, SurfaceCache, WholeSource};
use super::{KEY_LIGHT, MOST_QUICK_PIXELS};
use crate::model3d::relief::Grid;
use crate::model3d::render3d::Camera;
use crate::model3d::render3d::Projection;
use crate::ui::app::{CarveState, Machined, Machining, Quality3d, View3d, WindowLayout, Work};
use crate::ui::model::boardpicture::board_picture;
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

impl View3d {
    /// The light that casts shadows, when shadow shading is on. While it follows the viewer, the
    /// shadows are worked out again for each view, so they come in a step behind the turning.
    fn shadow_light(&self, layout: &WindowLayout) -> Option<[f32; 3]> {
        layout.shown.shadows.then(|| key_light(&self.cam, layout.shown.light_follows_viewer))
    }

    /// What the surface should be made from now.
    fn wanted_baked(&self, work: &Work, layout: &WindowLayout, key: &ImageKey) -> (BakedFor, f32) {
        let carved = self.carve.sim.is_some();
        let model = if carved { None } else { work.model.as_ref() };
        let top = model.map_or(0.0, |g| work.doc.machine.model_top(work.doc.job.thickness(), g.max() as f64) as f32);
        // While the tool is moving there's a new surface at every frame: a smaller one will do.
        let small = self.carve.anim.playing && carved;
        let shadows = self.shadow_light(layout).map(|l| l.map(f32::to_bits));
        ((self.surface.rev, key.size, carved, top.to_bits(), small, key.quality == Quality3d::Light, shadows), top)
    }

    /// Everything a picture needs, with the surface and wood kept if they haven't changed.
    pub(super) fn order(&self, work: &Work, layout: &WindowLayout, proj: &Projection, key: ImageKey) -> Order {
        let job = &work.doc.job;
        let (baked_for, top) = self.wanted_baked(work, layout, &key);
        let picture = board_picture(job, key.material);
        let wood_for = (key.material, key.size, picture.map(|p| p.key()));
        let old = self.surface.mesh.as_ref();
        let source = match old.filter(|c| c.baked_for == baked_for) {
            Some(c) => Source::Ready(c.baked.clone()),
            None => match (&self.carve.sim, &work.model) {
                (Some(s), _) if baked_for.4 => Source::Small(s.grid.clone()),
                (Some(s), _) if baked_for.5 => Source::Whole(Box::new(WholeSource::Grid(s.grid.clone()))),
                (Some(s), _) => Source::Whole(Box::new(WholeSource::Carved(s.clone()))),
                (None, Some(g)) => Source::Whole(Box::new(WholeSource::Grid(g.clone()))),
                (None, None) => Source::Whole(Box::new(WholeSource::Grid(Grid::new(job.width(), job.height(), 16, 0.0)))),
            },
        };
        Order {
            baked_for,
            source,
            top,
            thick: job.thickness() as f32,
            w: job.width() as f32,
            h: job.height() as f32,
            wood_for,
            wood: old.filter(|c| c.wood_for == wood_for).and_then(|c| c.wood.clone()),
            picture: picture.cloned(),
            // Only when it shows: on a fine carve this is many millions of cells.
            tags: (self.carve.sim.is_some() && self.carve.machined != Machined::Material).then(|| self.carve.tag.clone()),
            proj: *proj,
            rect: key.rect,
            solid: job.solid.map(|v| v as f32),
            fill: self.carve.fill.map(|v| v as f32),
            palette: work.doc.toolpaths.iter().map(|t| t.color.map(|v| v as f32)).collect(),
            machined: self.carve.machined,
            quick_pixels: self.surface.quick_pixels,
            layers: job.layers.clone(),
            light: key_light(&self.cam, layout.shown.light_follows_viewer),
            shadow_light: self.shadow_light(layout),
            // The plane lies at the model's zero; over a carving there's no model to show it against.
            plane: (layout.shown.modeling_plane && self.carve.sim.is_none() && work.model.is_some()).then_some(-top),
            key,
        }
    }

    fn keep_picture(&mut self, ctx: &egui::Context, done: Finished) {
        if done.key.fine {
            self.surface.picture_seconds = Some(done.seconds);
            if let Some(started) = self.surface.preview_started.filter(|_| !self.carve.anim.playing) {
                self.surface.preview_seconds = Some(started.elapsed().as_secs_f32());
                self.surface.preview_started = None;
            }
        }
        let old = self.surface.mesh.take();
        let texture = match old {
            Some(mut c) => {
                c.texture.set(done.picture, egui::TextureOptions::LINEAR);
                c.texture
            }
            None => ctx.load_texture("surface", done.picture, egui::TextureOptions::LINEAR),
        };
        self.surface.mesh = Some(SurfaceCache {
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
        let Some(job) = &mut self.surface.job else { return };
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
            self.surface.job = None;
        }
        if let Some(done) = latest {
            self.keep_picture(ctx, done);
        }
    }

    /// Moving the view: a picture right now from the surface already made, small enough to keep up.
    fn quick_picture(&mut self, work: &Work, layout: &WindowLayout, ctx: &egui::Context, proj: &Projection, key: ImageKey) {
        self.surface.job = None;
        let started = crate::platform::Instant::now();
        let mut order = self.order(work, layout, proj, key);
        if let Some(c) = &self.surface.mesh {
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
        if self.surface.in_background {
            self.surface.quick_pixels = (self.surface.quick_pixels * (QUICK_PICTURE_MS / took.max(1.0)).clamp(0.6, 1.25))
                .clamp(FEWEST_QUICK_PIXELS, MOST_QUICK_PIXELS);
        }
    }

    /// Orders a picture, away from the window unless the tests want it at once.
    fn order_surface(&mut self, work: &Work, layout: &WindowLayout, ctx: &egui::Context, proj: &Projection, key: ImageKey) {
        if let Some(job) = &self.surface.job {
            // Already on its way, or the tool is cutting: the latest wins when the last is done.
            if job.key == key || self.carve.anim.playing {
                return;
            }
        }
        let cutting = self.carve.anim.playing && self.surface.in_background;
        if cutting && self.surface.next_cut.is_some_and(|t| crate::platform::Instant::now() < t) {
            return;
        }
        self.surface.job = None;
        let before = crate::platform::Instant::now();
        let order = self.order(work, layout, proj, key.clone());
        // Copying a big carve is done on the window's time, so it may only take a share of it.
        self.surface.next_cut = cutting.then(|| crate::platform::Instant::now() + before.elapsed() * 4);
        let stop = Arc::new(AtomicBool::new(false));
        if !self.surface.in_background {
            let mut last = None;
            order.run(&stop, &mut |done| last = Some(done));
            if let Some(done) = last {
                self.keep_picture(ctx, done);
            }
            return;
        }
        let (send, pictures) = channel();
        if self.surface.sliced {
            let steps = Steps::new(order, send);
            self.surface.job =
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
        self.surface.job = Some(SurfaceJob { started: crate::platform::Instant::now(), key, stop, pictures, steps: None });
    }

    /// Has the picture the view needs made, if the one showing is not it.
    /// `moving` while the view moves or the tool cuts: quick pictures then, and one sharp one after.
    pub(super) fn update_picture(
        &mut self,
        work: &Work,
        layout: &WindowLayout,
        ctx: &egui::Context,
        proj: &Projection,
        moving: bool,
        key: ImageKey,
    ) {
        self.poll_surface(ctx);
        if self.surface.mesh.as_ref().is_none_or(|m| m.key != key) {
            // Only the view moved, and there's a surface: a quick picture at once. All else takes
            // its time away from the window, which goes on showing the last picture meanwhile.
            let (wanted, _) = self.wanted_baked(work, layout, &key);
            let same_surface = self.surface.mesh.as_ref().is_some_and(|m| {
                m.baked_for.0 == wanted.0
                    && m.baked_for.1 == wanted.1
                    && m.baked_for.2 == wanted.2
                    && m.baked_for.3 == wanted.3
                    && m.baked_for.5 == wanted.5
            });
            if moving && !self.carve.anim.playing && same_surface && self.surface.in_background {
                self.quick_picture(work, layout, ctx, proj, key);
            } else {
                self.order_surface(work, layout, ctx, proj, key);
            }
        }
        if self.surface.job.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(40));
        }
        if moving {
            ctx.request_repaint_after(std::time::Duration::from_millis(120));
        }
    }
}

impl Machining {
    /// Wood in the carve preview; the job's own appearance while modelling.
    pub(super) fn shown_material(&self, work: &Work, carve: &CarveState) -> Option<usize> {
        if carve.sim.is_some() || matches!(self.right, crate::ui::app::RightMode::Preview) {
            work.doc.job.preview_material
        } else {
            work.doc.job.material
        }
    }
}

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
