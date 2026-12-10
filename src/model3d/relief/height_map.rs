//! Heights brought in from a picture or a 3D model.

use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Heights brought in from a picture or a 3D model.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HeightMap {
    pub w: usize,
    pub h: usize,
    /// Rows from the low Y upward. 0 is nothing there; 1 to 65535 go from lowest to highest.
    pub data: Arc<Vec<u16>>,
    /// Bottom left corner on the job.
    pub at: [f64; 2],
    pub width: f64,
}

impl HeightMap {
    /// From 0 to 1 at a place on the job; `None` where there is nothing.
    pub(in crate::model3d) fn value(&self, x: f64, y: f64) -> Option<f32> {
        let per_cell = self.width / self.w as f64;
        let (u, v) = ((x - self.at[0]) / per_cell, (y - self.at[1]) / per_cell);
        if u < 0.0 || v < 0.0 || u >= self.w as f64 || v >= self.h as f64 {
            return None;
        }
        let at = |ix: usize, iy: usize| self.data[iy * self.w + ix];
        let (cx, cy) = (u as usize, v as usize);
        if at(cx, cy) == 0 {
            return None;
        }
        // Between the four nearest cell centres.
        let (fx, fy) = ((u - 0.5).max(0.0), (v - 0.5).max(0.0));
        let (ix, iy) = ((fx as usize).min(self.w - 1), (fy as usize).min(self.h - 1));
        let (nx, ny) = ((ix + 1).min(self.w - 1), (iy + 1).min(self.h - 1));
        let corners = [at(ix, iy), at(nx, iy), at(ix, ny), at(nx, ny)];
        let level = |raw: u16| (raw - 1) as f32 / 65534.0;
        // Beside an empty cell there is nothing to blend with.
        if corners.contains(&0) {
            return Some(level(at(cx, cy)));
        }
        let (tx, ty) = ((fx - ix as f64) as f32, (fy - iy as f64) as f32);
        let low = level(corners[0]) * (1.0 - tx) + level(corners[1]) * tx;
        let high = level(corners[2]) * (1.0 - tx) + level(corners[3]) * tx;
        Some(low * (1.0 - ty) + high * ty)
    }
}
