//! A grid of heights turned into a component's surface, the outline of where it stands, or a section along a line.

use crate::geometry::geom::{Field, Path, P};
use crate::model3d::relief::{Grid, HeightMap};
use std::sync::Arc;

/// A height grid as a component's own heights: every cell kept, nothing where it is 0.
pub fn surface_from(grid: &Grid) -> Option<(HeightMap, f64)> {
    let top = grid.data.iter().copied().fold(0.0f32, f32::max);
    if top <= 0.0 {
        return None;
    }
    let data = grid.data.iter().map(|&h| if h > 0.0 { 1 + ((h / top).clamp(0.0, 1.0) * 65534.0).round() as u16 } else { 0 }).collect();
    // The grid's points are cell corners; a height map's values sit in the middle of its cells.
    let half = grid.cell / 2.0;
    Some((HeightMap { w: grid.nx, h: grid.ny, data: Arc::new(data), at: [-half, -half], width: grid.nx as f64 * grid.cell }, top as f64))
}

/// The outlines of where a height grid stands above nothing, as closed shapes.
pub fn outline_of(grid: &Grid) -> Vec<Path> {
    // A ring of nothing round the edge, so every outline closes.
    let (nx, ny) = (grid.nx + 2, grid.ny + 2);
    let mut d = vec![-1.0f32; nx * ny];
    for iy in 0..grid.ny {
        for ix in 0..grid.nx {
            if grid.data[iy * grid.nx + ix] > 0.0 {
                d[(iy + 1) * nx + ix + 1] = 1.0;
            }
        }
    }
    let field = Field { x0: -grid.cell, y0: -grid.cell, cell: grid.cell, nx, ny, d };
    field.contours(0.0).into_iter().filter(|l| l.len() >= 3).map(Path::closed).collect()
}

/// The model's height along the line from `a` to `b`, as an open line drawn on it: each height
/// stands off the line to its left, so the section reads upright when the line goes left to
/// right. Burin's choice of where to draw it.
pub fn section_path(grid: &Grid, a: P, b: P) -> Option<Path> {
    let len = (b[0] - a[0]).hypot(b[1] - a[1]);
    if len < crate::geometry::geom::SAME {
        return None;
    }
    let (ux, uy) = ((b[0] - a[0]) / len, (b[1] - a[1]) / len);
    let steps = ((len / grid.cell).ceil() as usize).clamp(2, 4000);
    let pts: Vec<P> = (0..=steps)
        .map(|k| {
            let s = len * k as f64 / steps as f64;
            let (x, y) = (a[0] + ux * s, a[1] + uy * s);
            let h = grid.sample(x, y) as f64;
            [x - uy * h, y + ux * h]
        })
        .collect();
    Some(Path::open(pts))
}
