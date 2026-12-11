//! A brush that prints the shape of a component.

use crate::geom::SAME;
use crate::model3d::relief::Grid;

/// A brush in the shape of a component: its heights, from 0 to 1, `grid.cell` apart.
#[derive(Clone, Debug)]
pub(super) struct ShapedBrush {
    pub(super) name: String,
    grid: Grid,
    /// Its longest side and its height, on the job.
    pub(super) side: f64,
    pub(super) height: f64,
}

impl ShapedBrush {
    /// The brush a component's heights make; none when it's empty.
    pub(super) fn of(name: &str, g: &Grid) -> Option<ShapedBrush> {
        let top = g.max();
        let on = |k: &usize| g.data[*k] > 0.0;
        let cells: Vec<usize> = (0..g.data.len()).filter(on).collect();
        let (x0, x1) = (cells.iter().map(|k| k % g.nx).min()?, cells.iter().map(|k| k % g.nx).max()?);
        let (y0, y1) = (cells.iter().map(|k| k / g.nx).min()?, cells.iter().map(|k| k / g.nx).max()?);
        let (nx, ny) = (x1 - x0 + 1, y1 - y0 + 1);
        let data = (0..nx * ny).map(|k| (g.data[(y0 + k / nx) * g.nx + x0 + k % nx] / top).max(0.0)).collect();
        let side = (nx.max(ny) as f64 * g.cell).max(g.cell);
        Some(ShapedBrush { name: name.into(), grid: Grid { nx, ny, cell: g.cell, data }, side, height: top as f64 })
    }

    /// How high it is, from 0 to 1, this far from its middle, when it's `diameter` across.
    pub(super) fn share(&self, dx: f64, dy: f64, diameter: f64) -> f64 {
        let k = self.side / diameter.max(SAME);
        let g = &self.grid;
        let x = dx * k / g.cell + (g.nx as f64 - 1.0) / 2.0;
        let y = dy * k / g.cell + (g.ny as f64 - 1.0) / 2.0;
        let (ix, iy) = (x.round(), y.round());
        if ix < 0.0 || iy < 0.0 || ix >= g.nx as f64 || iy >= g.ny as f64 {
            return 0.0;
        }
        if g.nx < 2 || g.ny < 2 {
            return g.data[iy as usize * g.nx + ix as usize] as f64;
        }
        g.sample(x * g.cell, y * g.cell) as f64
    }
}
