//! Turns job positions into screen positions, and back.

use super::camera::Camera;
use crate::model3d::relief::Grid;
use egui::{pos2, vec2, Pos2, Rect};

/// How much of the 3D view the board takes when the view is fitted, along the side that limits it
/// (a share of that side, from 0 to 1).
const VIEW_FILL: f32 = 0.67;

/// Turns job positions into screen positions.
#[derive(Clone, Copy)]
pub struct Projection {
    centre: Pos2,
    mid: [f32; 2],
    sin: f32,
    cos: f32,
    tilt_sin: f32,
    tilt_cos: f32,
    pub(super) scale: f32,
    distance: f32,
    flat: bool,
}

impl Projection {
    pub fn new(cam: Camera, rect: Rect, width: f64, height: f64) -> Self {
        let size = width.max(height) as f32;
        let mut p = Projection {
            centre: pos2(0.0, 0.0),
            mid: [width as f32 / 2.0, height as f32 / 2.0],
            sin: cam.yaw.sin(),
            cos: cam.yaw.cos(),
            tilt_sin: cam.tilt.sin(),
            tilt_cos: cam.tilt.cos(),
            scale: 1.0,
            distance: size * 3.5,
            flat: cam.flat,
        };
        // The board as it is turned, fitted to the view and centred in it: the board's outline
        // takes about two thirds of the view (642 of 953 pixels high for a 10 x 10 inch job).
        let (w, h) = (width as f32, height as f32);
        let corners = [p.project(0.0, 0.0, 0.0), p.project(w, 0.0, 0.0), p.project(0.0, h, 0.0), p.project(w, h, 0.0)];
        let (lo, hi) = corners.iter().fold((pos2(f32::MAX, f32::MAX), pos2(f32::MIN, f32::MIN)), |(lo, hi), q| (lo.min(*q), hi.max(*q)));
        let (bw, bh) = ((hi.x - lo.x).max(1e-6), (hi.y - lo.y).max(1e-6));
        p.scale = VIEW_FILL * (rect.width() / bw).min(rect.height() / bh) * cam.zoom;
        let middle = vec2((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0) * p.scale;
        p.centre = rect.center() + cam.pan - middle;
        p
    }

    pub fn project(&self, x: f32, y: f32, z: f32) -> Pos2 {
        let (dx, dy) = (x - self.mid[0], y - self.mid[1]);
        let vx = dx * self.cos - dy * self.sin;
        let vy = dx * self.sin + dy * self.cos;
        let up = vy * self.tilt_cos + z * self.tilt_sin;
        let depth = -vy * self.tilt_sin + z * self.tilt_cos;
        let k = if self.flat { 1.0 } else { self.distance / (self.distance - depth).max(self.distance * 0.1) } * self.scale;
        pos2(self.centre.x + vx * k, self.centre.y - up * k)
    }

    /// The eye and the direction of the line of sight through a screen point, in job space.
    pub(super) fn ray(&self, at: Pos2) -> ([f32; 3], [f32; 3]) {
        let (px, py) = ((at.x - self.centre.x) / self.scale, (self.centre.y - at.y) / self.scale);
        let world = |vx: f32, up: f32, depth: f32| {
            let vy = up * self.tilt_cos - depth * self.tilt_sin;
            let z = up * self.tilt_sin + depth * self.tilt_cos;
            [vx * self.cos + vy * self.sin, -vx * self.sin + vy * self.cos, z]
        };
        let (eye, dir) = if self.flat {
            (world(px, py, self.distance), world(0.0, 0.0, -self.distance))
        } else {
            (world(0.0, 0.0, self.distance), world(px, py, -self.distance))
        };
        ([eye[0] + self.mid[0], eye[1] + self.mid[1], eye[2]], dir)
    }

    /// Where the line of sight through a screen point first meets a model whose base is `sunk`
    /// under the material's top.
    pub fn meets(&self, at: Pos2, model: &Grid, sunk: f64) -> Option<[f64; 3]> {
        let (eye, dir) = self.ray(at);
        let sunk = sunk as f32;
        let (low, high) = model.data.iter().fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(*v), h.max(*v)));
        let tall = (high - low).max(1e-4);
        let cross = |z: f32| (z - sunk - eye[2]) / dir[2].min(-1e-4);
        let (from, to) = (cross(high + tall * 0.01).max(0.0), cross(low - tall * 0.01));
        let (wide, deep) = ((model.nx - 1) as f32 * model.cell as f32, (model.ny - 1) as f32 * model.cell as f32);
        let steps = 2000;
        (0..=steps).find_map(|k| {
            let t = from + (to - from) * k as f32 / steps as f32;
            let p = [eye[0] + dir[0] * t, eye[1] + dir[1] * t, eye[2] + dir[2] * t];
            let on = (0.0..=wide).contains(&p[0]) && (0.0..=deep).contains(&p[1]);
            (on && p[2] <= model.sample(p[0] as f64, p[1] as f64) - sunk).then(|| p.map(|v| v as f64))
        })
    }

    /// The job position on the material's top under a screen point.
    pub fn unproject(&self, p: Pos2) -> [f64; 2] {
        let (px, py) = ((p.x - self.centre.x) as f64 / self.scale as f64, (self.centre.y - p.y) as f64 / self.scale as f64);
        let (ts, tc) = (self.tilt_sin as f64, self.tilt_cos as f64);
        // Seen nearly edge on, or past the horizon, it's as if it were seen at a slight angle.
        let least = 0.02;
        let lean = if self.flat { 0.0 } else { ts / self.distance as f64 };
        let vy = py / (tc - py * lean).max(least);
        let vx = px * (1.0 + vy * lean);
        let (sin, cos) = (self.sin as f64, self.cos as f64);
        [vx * cos + vy * sin + self.mid[0] as f64, -vx * sin + vy * cos + self.mid[1] as f64]
    }

    /// How many points long a unit of the job is at its middle.
    pub fn scale(&self) -> f32 {
        self.scale
    }
}
