//! The grid of heights.

/// `data` is laid out by rows from y = 0 upward; `cell` is the spacing in job units.
#[derive(Clone, Debug)]
pub struct Grid {
    pub nx: usize,
    pub ny: usize,
    pub cell: f64,
    pub data: Vec<f32>,
}

impl Grid {
    pub fn new(width: f64, height: f64, max_points: usize, fill: f32) -> Grid {
        // A side of no size (or no number) still gets two rows of points, and a very thin shape
        // no more points along its length than the whole grid may have.
        let side = |v: f64| if v.is_finite() && v > 0.0 { v } else { 0.0 };
        let (width, height) = (side(width), side(height));
        let most = max_points.max(4) as f64;
        let cell = (width * height / most).sqrt().max(width.max(height) / (most / 2.0)).max(crate::geometry::geom::NEAR);
        let nx = ((width / cell).ceil() as usize + 1).max(2);
        let ny = ((height / cell).ceil() as usize + 1).max(2);
        Grid { nx, ny, cell, data: vec![fill; nx * ny] }
    }

    /// Interpolated value; positions outside the grid use the nearest edge.
    pub fn sample(&self, x: f64, y: f64) -> f32 {
        let fx = (x / self.cell).clamp(0.0, (self.nx - 1) as f64);
        let fy = (y / self.cell).clamp(0.0, (self.ny - 1) as f64);
        let (ix, iy) = ((fx as usize).min(self.nx - 2), (fy as usize).min(self.ny - 2));
        let (tx, ty) = ((fx - ix as f64) as f32, (fy - iy as f64) as f32);
        let at = |x: usize, y: usize| self.data[y * self.nx + x];
        let a = at(ix, iy) * (1.0 - tx) + at(ix + 1, iy) * tx;
        let b = at(ix, iy + 1) * (1.0 - tx) + at(ix + 1, iy + 1) * tx;
        a * (1.0 - ty) + b * ty
    }

    pub fn max(&self) -> f32 {
        self.data.iter().copied().fold(f32::MIN, f32::max)
    }
}
