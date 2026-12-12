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
        let cell = (width * height / most).sqrt().max(width.max(height) / (most / 2.0)).max(burin_geometry::geom::NEAR);
        let nx = ((width / cell).ceil() as usize + 1).max(2);
        let ny = ((height / cell).ceil() as usize + 1).max(2);
        Grid { nx, ny, cell, data: vec![fill; nx * ny] }
    }

    /// Whether it is the grid `new` makes for a job of this size: its last row and column reach
    /// the job's far sides, by less than a cell. A grid made before the job changed size or units
    /// is not.
    pub fn covers(&self, width: f64, height: f64) -> bool {
        let fits = |cells: usize, side: f64| {
            let reach = (cells - 1) as f64 * self.cell;
            reach >= side - self.cell * 1e-6 && reach < side + self.cell * 1.000_001
        };
        fits(self.nx, width) && fits(self.ny, height)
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

    /// The box around the cells raised above the sheet.
    pub fn raised_box(&self) -> Option<([f64; 2], [f64; 2])> {
        let mut b: Option<([f64; 2], [f64; 2])> = None;
        for iy in 0..self.ny {
            for ix in 0..self.nx {
                if self.data[iy * self.nx + ix] > 0.0 {
                    let p = [ix as f64 * self.cell, iy as f64 * self.cell];
                    b = Some(b.map_or((p, p), |(l, h)| ([l[0].min(p[0]), l[1].min(p[1])], [h[0].max(p[0]), h[1].max(p[1])])));
                }
            }
        }
        b
    }

    pub fn max(&self) -> f32 {
        self.data.iter().copied().fold(f32::MIN, f32::max)
    }
}
