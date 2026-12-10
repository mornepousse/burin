//! The colour of the wood at each spot of the board, worked out once.

use crate::model3d::render3d::par_rows;

/// Grain runs through the wood: each level down shows a slightly different layer.
pub(super) const GRAIN_PER_DEPTH: f32 = 1.2;

/// Wood colours worked out ahead, since the grain is slow to compute at every pixel.
pub(super) struct WoodTable {
    nx: usize,
    ny: usize,
    /// Job units per table step.
    step: f32,
    /// The Y of the table's first row; below 0 for the layers lower in the wood.
    y0: f32,
    rgb: Vec<[f32; 3]>,
}

impl WoodTable {
    /// The colours of a board, as `colour` gives them at each place.
    pub(super) fn of(w: f32, h: f32, thick: f32, colour: impl Fn(f32, f32) -> [f32; 3] + Sync) -> WoodTable {
        let size = w.max(h);
        let step = size / 1024.0;
        let y0 = -thick * GRAIN_PER_DEPTH - step;
        let (nx, ny) = ((w / step).ceil() as usize + 2, (((h - y0) / step).ceil() as usize + 2).min(4096));
        let mut rgb = vec![[0f32; 3]; nx * ny];
        par_rows(&mut rgb, nx, |y, row| {
            for (x, out) in row.iter_mut().enumerate() {
                *out = colour(x as f32 * step, y0 + y as f32 * step);
            }
        });
        WoodTable { nx, ny, step, y0, rgb }
    }

    pub(super) fn at(&self, x: f32, y: f32) -> [f32; 3] {
        let fx = (x / self.step).clamp(0.0, (self.nx - 1) as f32);
        let fy = ((y - self.y0) / self.step).clamp(0.0, (self.ny - 1) as f32);
        let (ix, iy) = ((fx as usize).min(self.nx - 2), (fy as usize).min(self.ny - 2));
        let (tx, ty) = (fx - ix as f32, fy - iy as f32);
        let i = iy * self.nx + ix;
        let (a, b, c, d) = (self.rgb[i], self.rgb[i + 1], self.rgb[i + self.nx], self.rgb[i + self.nx + 1]);
        std::array::from_fn(|k| (a[k] * (1.0 - tx) + b[k] * tx) * (1.0 - ty) + (c[k] * (1.0 - tx) + d[k] * tx) * ty)
    }
}
