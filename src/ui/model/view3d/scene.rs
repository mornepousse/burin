//! What a picture is drawn from: follows each line of sight to the surface and colours what it meets.

use super::projection::Projection;
use super::types::{Hit, Raster};
use crate::model3d::render3d::Baked;
use crate::model3d::render3d::{lit, par_rows};
use crate::model3d::render3d::{WoodTable, GRAIN_PER_DEPTH};
use crate::ui::app::Machined;
use egui::{pos2, Color32, Pos2, Rect};
use std::sync::atomic::{AtomicBool, Ordering};

/// How close to the modeling plane, in cells, a point of the surface counts as lying on it. The
/// rays find a flat surface only to about this much, so a whole job at 0 (a zero plane) would
/// otherwise come out striped.
const PLANE_REACH: f32 = 0.05;

/// How solid the modeling plane is drawn, from 0 (not seen) to 1 (hides what is behind).
pub(super) const MODELING_PLANE_OPACITY: f32 = 0.4;

/// Everything needed to work out the colour of one spot.
pub(super) struct Scene<'a> {
    pub(super) proj: Projection,
    pub(super) baked: &'a Baked,
    pub(super) wood: Option<&'a WoodTable>,
    pub(super) solid: [f32; 3],
    /// The board's layers, coloured by depth.
    pub(super) layers: &'a crate::model3d::layers::BoardLayers,
    /// Which toolpath cut each cell, when the machined area is coloured.
    pub(super) tags: Option<&'a [u8]>,
    pub(super) machined: Machined,
    pub(super) fill: [f32; 3],
    pub(super) palette: Vec<[f32; 3]>,
    /// Where the main light comes from.
    pub(super) light: [f32; 3],
    /// The quick picture: the grid alone, not the true surface.
    pub(super) quick: bool,
    /// Set when the picture is no longer wanted.
    pub(super) stop: Option<&'a AtomicBool>,
    /// The modeling plane's height, when it's drawn.
    pub(super) plane: Option<f32>,
}

impl Scene<'_> {
    fn surface_height(&self, x: f32, y: f32) -> f32 {
        if self.quick {
            self.baked.raw_height(x, y)
        } else {
            self.baked.height(x, y)
        }
    }

    fn stopped(&self) -> bool {
        self.stop.is_some_and(|s| s.load(Ordering::Relaxed))
    }

    /// Follows the line of sight through a screen point until it meets the material.
    pub(super) fn trace(&self, at: Pos2) -> Option<Hit> {
        let b = self.baked;
        let (o, d) = self.proj.ray(at);
        let (t0, t1, entry) = self.through_block(o, d)?;
        let point = |t: f32| [o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t];
        let first = point(t0);
        if entry != 2 && self.is_solid(first) {
            let mut n = [0.0; 3];
            n[entry] = -d[entry].signum();
            return Some(Hit { p: first, side: Some(n) });
        }
        if self.is_solid(first)
            || (entry == 2
                && first[2] <= self.surface_height(first[0], first[1]) + 1e-6
                && !b.is_air(self.surface_height(first[0], first[1])))
        {
            return Some(Hit { p: first, side: None });
        }
        self.first_solid(point, d, t0, t1)
    }

    /// Where a line of sight, from `o` along `d`, is inside the block of material: from how far to
    /// how far along it, and across which axis it comes in (2 is from above or below). None when it
    /// misses the block.
    fn through_block(&self, o: [f32; 3], d: [f32; 3]) -> Option<(f32, f32, usize)> {
        let b = self.baked;
        let (mut t0, mut t1) = (0f32, f32::MAX);
        let mut entry = 2;
        for (axis, lo, hi) in [(0, 0.0, b.w), (1, 0.0, b.h), (2, b.floor, b.z_max)] {
            if d[axis].abs() < 1e-9 {
                if o[axis] < lo || o[axis] > hi {
                    return None;
                }
                continue;
            }
            let (p, q) = ((lo - o[axis]) / d[axis], (hi - o[axis]) / d[axis]);
            let (near, far) = if p < q { (p, q) } else { (q, p) };
            if near > t0 {
                t0 = near;
                entry = axis;
            }
            t1 = t1.min(far);
            if t0 > t1 {
                return None;
            }
        }
        Some((t0, t1, entry))
    }

    /// Whether a point is in the material: at or under the surface, where there is any.
    fn is_solid(&self, p: [f32; 3]) -> bool {
        let h = self.surface_height(p[0], p[1]);
        p[2] <= h && !self.baked.is_air(h)
    }

    /// Walks along a line of sight, whose points are `point(t)` and whose direction is `d`, from
    /// `t0` to `t1` until it is in the material, then closes in on where it went in.
    fn first_solid(&self, point: impl Fn(f32) -> [f32; 3], d: [f32; 3], t0: f32, t1: f32) -> Option<Hit> {
        let b = self.baked;
        // Steps of under a cell across, and never skipping the whole depth when looking straight down.
        let across = d[0].hypot(d[1]).max(1e-9);
        let range = (b.z_max - b.floor).max(b.cell);
        let step = (0.7 * b.cell / across).min(range / (3.0 * d[2].abs().max(1e-9)));
        let mut before = t0;
        let mut t = t0;
        while t < t1 {
            t = (t + step).min(t1);
            if self.is_solid(point(t)) {
                let (mut lo, mut hi) = (before, t);
                for _ in 0..9 {
                    let mid = (lo + hi) / 2.0;
                    if self.is_solid(point(mid)) {
                        hi = mid;
                    } else {
                        lo = mid;
                    }
                }
                return Some(Hit { p: point(hi), side: None });
            }
            before = t;
        }
        None
    }

    pub(super) fn colour(&self, hit: Hit) -> [f32; 3] {
        let [x, y, z] = hit.p;
        // Lit from behind: only the light coming through what is left below this spot shows.
        if let Some(glow) = self.layers.glow((z - self.baked.floor) as f64) {
            return glow;
        }
        let mut base = match self.wood {
            Some(table) => table.at(x, y + z * GRAIN_PER_DEPTH),
            None => self.solid,
        };
        // A painted or layered board: the colour of the layer at this depth.
        if let Some(c) = self.layers.colour_at(-z as f64) {
            base = c.map(|v| v as f32);
        }
        if let (Some(tags), true) = (self.tags, z < -1e-3 && self.machined != Machined::Material && hit.side.is_none()) {
            let b = self.baked;
            let i = ((x / b.cell).round() as usize).min(b.nx - 1);
            let j = ((y / b.cell).round() as usize).min(b.ny - 1);
            let tag = tags.get(j * b.nx + i).copied().unwrap_or(255) as usize;
            base = match (self.machined, self.palette.get(tag)) {
                (Machined::Toolpath, Some(c)) => *c,
                _ => self.fill,
            };
        }
        let light = match hit.side {
            Some(n) => lit(n, 0.85, 0.0, self.light),
            None => self.baked.brightness_of(x, y, z, !self.quick, self.light),
        };
        let shaded = base.map(|v| (v * light).min(255.0));
        // The modeling plane, white and see-through (0.4, colour `0xffffff`), shows where
        // nothing of the model stands above it.
        match self.plane {
            Some(at) if hit.side.is_none() && (z - at).abs() <= self.baked.cell * PLANE_REACH + 1e-5 => {
                shaded.map(|v| v * (1.0 - MODELING_PLANE_OPACITY) + 255.0 * MODELING_PLANE_OPACITY)
            }
            _ => shaded,
        }
    }

    /// The colour of one pixel, averaged over `samples` x `samples` spots.
    fn pixel(&self, rect: Rect, pw: f32, ph: f32, x: usize, y: usize, samples: usize) -> Color32 {
        let share = 1.0 / (samples * samples) as f32;
        let mut sum = [0f32; 3];
        let mut cover = 0f32;
        for j in 0..samples {
            for i in 0..samples {
                let at = pos2(
                    rect.left() + (x as f32 + (i as f32 + 0.5) / samples as f32) * pw,
                    rect.top() + (y as f32 + (j as f32 + 0.5) / samples as f32) * ph,
                );
                if let Some(hit) = self.trace(at) {
                    let c = self.colour(hit);
                    sum = [sum[0] + c[0], sum[1] + c[1], sum[2] + c[2]];
                    cover += 1.0;
                }
            }
        }
        if cover > 0.0 {
            Color32::from_rgba_premultiplied(
                (sum[0] * share) as u8,
                (sum[1] * share) as u8,
                (sum[2] * share) as u8,
                (cover * share * 255.0) as u8,
            )
        } else {
            Color32::TRANSPARENT
        }
    }

    /// Draws at `samples` spots a side, then looks again much closer wherever colours jump
    /// from one pixel to the next: that is where edges would look like stairs.
    pub(super) fn render(&self, rect: Rect, width: usize, height: usize, samples: usize, refine: usize) -> Vec<Color32> {
        let mut out = vec![Color32::TRANSPARENT; width * height];
        let raster = Raster::new(rect, width, height);
        par_rows(&mut out, width, |y, row| {
            if self.stopped() {
                return;
            }
            self.base_row(&raster, y, row, samples);
        });
        if refine <= samples || self.stopped() {
            return out;
        }
        let first = out.clone();
        let first_ref = &first;
        par_rows(&mut out, width, |y, row| {
            if self.stopped() {
                return;
            }
            self.refine_row(&raster, first_ref, y, row, refine);
        });
        out
    }

    /// One row of the picture at `samples` spots a side.
    pub(super) fn base_row(&self, raster: &Raster, y: usize, row: &mut [Color32], samples: usize) {
        for (x, pixel) in row.iter_mut().enumerate() {
            *pixel = self.pixel(raster.rect, raster.pw, raster.ph, x, y, samples);
        }
    }

    /// One row looked at again, closer, wherever its colour jumps from a neighbour's in `first`.
    pub(super) fn refine_row(&self, raster: &Raster, first: &[Color32], y: usize, row: &mut [Color32], refine: usize) {
        let Raster { rect, pw, ph, width, height } = *raster;
        let jump = |a: Color32, b: Color32| {
            let d = |p: u8, q: u8| (p as i32 - q as i32).abs();
            d(a.r(), b.r()) + d(a.g(), b.g()) + d(a.b(), b.b()) + d(a.a(), b.a()) > 14
        };
        for (x, pixel) in row.iter_mut().enumerate() {
            let here = first[y * width + x];
            let mut edge = false;
            for ny in y.saturating_sub(1)..=(y + 1).min(height - 1) {
                for nx in x.saturating_sub(1)..=(x + 1).min(width - 1) {
                    edge |= jump(here, first[ny * width + nx]);
                }
            }
            if edge {
                *pixel = self.pixel(rect, pw, ph, x, y, refine);
            }
        }
    }
}
