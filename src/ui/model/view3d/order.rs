//! An order for a picture of the surface: all it takes to draw one away from the window.

use super::image_key::ImageKey;
use super::types::{BakedFor, Finished, Source, Stage, WholeSource, WoodFor};
use crate::model3d::layers::BoardLayers;
use crate::model3d::render3d::wood;
use crate::model3d::render3d::Baked;
use crate::model3d::render3d::Projection;
use crate::model3d::render3d::Scene;
use crate::model3d::render3d::WoodTable;
use crate::project::pictures::BoardPicture;
use crate::project::MATERIALS;
use crate::ui::app::{Machined, Quality3d};
use egui::Rect;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Spots per side of a pixel on edges, in the first full-sized picture.
const FIRST_EDGE_SAMPLES: usize = 3;

/// The finished picture in a browser: at most this many pixels. Burin's choice.
const WEB_FINE_PIXELS: f32 = 1_500_000.0;
/// The finished picture in a browser: at most this many samples, all pixels together. Burin's choice.
const WEB_FINE_SAMPLES: usize = 2_000_000;

/// Everything needed to make a picture, owned, so it can go to another thread.
pub(super) struct Order {
    pub(super) key: ImageKey,
    pub(super) baked_for: BakedFor,
    pub(super) source: Source,
    pub(super) top: f32,
    pub(super) thick: f32,
    pub(super) w: f32,
    pub(super) h: f32,
    pub(super) wood_for: WoodFor,
    pub(super) wood: Option<Arc<WoodTable>>,
    /// The board's own picture, when it looks like one.
    pub(super) picture: Option<BoardPicture>,
    /// Which toolpath cut each cell, only when the machined area is coloured.
    pub(super) tags: Option<Vec<u8>>,
    pub(super) proj: Projection,
    pub(super) rect: Rect,
    pub(super) solid: [f32; 3],
    pub(super) fill: [f32; 3],
    pub(super) palette: Vec<[f32; 3]>,
    pub(super) machined: Machined,
    pub(super) quick_pixels: f32,
    pub(super) layers: BoardLayers,
    pub(super) light: [f32; 3],
    /// The light that casts shadows, when they are on.
    pub(super) shadow_light: Option<[f32; 3]>,
    /// The modeling plane's height, when it's drawn.
    pub(super) plane: Option<f32>,
}

impl Order {
    pub(super) fn scene<'a>(
        &'a self,
        baked: &'a Baked,
        wood: Option<&'a WoodTable>,
        stage: Stage,
        stop: Option<&'a AtomicBool>,
    ) -> Scene<'a> {
        Scene {
            proj: self.proj,
            baked,
            wood,
            solid: self.solid,
            layers: &self.layers,
            tags: self.tags.as_deref(),
            machined: self.machined,
            fill: self.fill,
            palette: self.palette.clone(),
            light: self.light,
            quick: stage != Stage::Last,
            stop,
            plane: self.plane,
        }
    }

    /// The picture's width and height, and the spots per side of a pixel, then on its edges.
    pub(super) fn sizes(&self, baked: &Baked, stage: Stage) -> (usize, usize, usize, usize) {
        let (width, height, samples) =
            picture_size(self.rect, self.key.pixels_per_point, self.proj.scale, baked.cell, stage != Stage::Moving, self.quick_pixels);
        let (most, edges) = self.key.quality.samples();
        let (samples, refine) = match stage {
            Stage::Moving => (1, 1),
            Stage::First => (1, FIRST_EDGE_SAMPLES),
            Stage::Last => (samples.min(most), edges),
        };
        (width, height, samples, refine)
    }

    fn draw(&self, baked: &Baked, wood: Option<&WoodTable>, stage: Stage, stop: &AtomicBool) -> egui::ColorImage {
        let scene = self.scene(baked, wood, stage, Some(stop));
        let (width, height, samples, refine) = self.sizes(baked, stage);
        egui::ColorImage::new([width, height], scene.render(self.rect, width, height, samples, refine))
    }

    /// The stages a picture goes through: one small one while the view moves; otherwise something
    /// good to look at right away, then as good as the chosen quality asks.
    pub(super) fn stages(&self) -> Vec<Stage> {
        if !self.key.fine {
            vec![Stage::Moving]
        } else if self.key.quality != Quality3d::Light {
            vec![Stage::First, Stage::Last]
        } else {
            vec![Stage::Last]
        }
    }

    /// The surface and the wood, made if they aren't already.
    pub(super) fn prepare(&self) -> (Arc<Baked>, Option<Arc<WoodTable>>) {
        let wood = self.wood.clone().or_else(|| {
            self.wood_for.0.map(|m| {
                if let Some((img, p)) = self.picture.as_ref().and_then(|p| Some((p.image()?, p))) {
                    let wide = p.wide as f32;
                    return Arc::new(WoodTable::of(self.w, self.h, self.thick, |x, y| {
                        crate::project::pictures::board_colour(&img, wide, x, y)
                    }));
                }
                let (_, a, b) = MATERIALS[m.min(MATERIALS.len() - 1)];
                let size = self.w.max(self.h);
                Arc::new(WoodTable::of(self.w, self.h, self.thick, |x, y| wood(a, b, x / size * 10.0, y / size * 10.0)))
            })
        });
        let (top, thick, w, h) = (self.top, self.thick, self.w, self.h);
        let baked = match &self.source {
            Source::Ready(b) => b.clone(),
            Source::Small(g) => Arc::new(Baked::quick_lit(g, top, thick, w, h, self.shadow_light)),
            Source::Whole(whole) => {
                let baked = match whole.as_ref() {
                    WholeSource::Carved(s) => Baked::lit_by(&s.grid, Some(s), top, thick, w, h, self.shadow_light),
                    WholeSource::Grid(g) => Baked::lit_by(g, None, top, thick, w, h, self.shadow_light),
                };
                Arc::new(baked)
            }
        };
        (baked, wood)
    }

    /// Makes the picture, handing over each one as it is ready, unless it is no longer wanted.
    pub(super) fn run(self, stop: &AtomicBool, hand_over: &mut dyn FnMut(Finished)) {
        let started = crate::platform::Instant::now();
        let (baked, wood) = self.prepare();
        if stop.load(Ordering::Relaxed) {
            return;
        }
        if !self.key.fine {
            let picture = self.draw(&baked, wood.as_deref(), Stage::Moving, stop);
            if !stop.load(Ordering::Relaxed) {
                hand_over(Finished {
                    key: self.key.clone(),
                    baked_for: self.baked_for,
                    baked,
                    wood_for: self.wood_for,
                    wood,
                    picture,
                    seconds: started.elapsed().as_secs_f32(),
                });
            }
            return;
        }
        // Something good to look at right away; the rest of the time only cleans it up.
        if self.key.quality != Quality3d::Light {
            let picture = self.draw(&baked, wood.as_deref(), Stage::First, stop);
            if stop.load(Ordering::Relaxed) {
                return;
            }
            let key = ImageKey { fine: false, ..self.key.clone() };
            hand_over(Finished {
                key,
                baked_for: self.baked_for,
                baked: baked.clone(),
                wood_for: self.wood_for,
                wood: wood.clone(),
                picture,
                seconds: started.elapsed().as_secs_f32(),
            });
        }
        let picture = self.draw(&baked, wood.as_deref(), Stage::Last, stop);
        if !stop.load(Ordering::Relaxed) {
            hand_over(Finished {
                key: self.key,
                baked_for: self.baked_for,
                baked,
                wood_for: self.wood_for,
                wood,
                picture,
                seconds: started.elapsed().as_secs_f32(),
            });
        }
    }
}

/// Picture size and samples per pixel: quick while things move, sharp once they stop.
pub(super) fn picture_size(
    rect: Rect,
    pixels_per_point: f32,
    scale: f32,
    cell: f32,
    fine: bool,
    quick_pixels: f32,
) -> (usize, usize, usize) {
    // A browser works it out on one core: fewer samples, and no more pixels than this.
    let fine_samples: usize = if crate::platform::WEB { WEB_FINE_SAMPLES } else { 8_000_000 };
    let (mut w, mut h) = ((rect.width() * pixels_per_point).max(1.0), (rect.height() * pixels_per_point).max(1.0));
    if fine && crate::platform::WEB && w * h > WEB_FINE_PIXELS {
        let shrink = (WEB_FINE_PIXELS / (w * h)).sqrt();
        w *= shrink;
        h *= shrink;
    }
    if !fine {
        let shrink = (quick_pixels / (w * h)).sqrt().min(1.0);
        w *= shrink;
        h *= shrink;
        return ((w as usize).max(1), (h as usize).max(1), 1);
    }
    let (w, h) = (w.round() as usize, h.round() as usize);
    // Fine enough to land on every cell of the simulation, so thin grooves don't vanish.
    let cells_per_pixel = 1.0 / (pixels_per_point * scale * cell).max(1e-6);
    let mut samples = (cells_per_pixel.ceil() as usize).clamp(1, 3);
    while samples > 1 && w * h * samples * samples > fine_samples {
        samples -= 1;
    }
    (w, h, samples)
}
