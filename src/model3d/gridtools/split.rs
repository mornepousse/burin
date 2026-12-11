//! A component's grid split in two by a vector.

use crate::geometry::geom::Path;
use crate::model3d::relief::{self, Grid};

/// Which part of a component's grid each cell goes to when a vector splits it: inside and outside a closed
/// vector, or the two sides of an open one, which counts as a wall. `None` unless both parts hold heights.
pub fn split_parts(grid: &Grid, vector: &[Path]) -> Option<Vec<Option<bool>>> {
    let (nx, ny) = (grid.nx, grid.ny);
    let full = |k: usize| grid.data[k] > 0.0;
    let parts: Vec<Option<bool>> = if vector.iter().all(|p| p.closed) {
        let inside = relief::raster_mask(vector, nx, ny, grid.cell);
        (0..nx * ny).map(|k| full(k).then_some(inside[k])).collect()
    } else {
        let wall = wall_cells(grid, vector);
        let (mut label, areas) = areas_apart(grid, &wall);
        if areas != 2 {
            return None;
        }
        join_wall_cells(grid, &mut label);
        label.iter().map(|l| (*l != usize::MAX).then_some(*l == 0)).collect()
    };
    let has = |side: bool| parts.contains(&Some(side));
    (has(true) && has(false)).then_some(parts)
}

/// The cells beside the cell `k` of a grid `nx` by `ny`: left, right, below, above.
fn beside(k: usize, nx: usize, ny: usize) -> [Option<usize>; 4] {
    let (x, y) = (k % nx, k / nx);
    [(x > 0).then(|| k - 1), (x + 1 < nx).then(|| k + 1), (y > 0).then(|| k - nx), (y + 1 < ny).then(|| k + nx)]
}

/// The vector's cells, close enough together that nothing gets past on a side.
fn wall_cells(grid: &Grid, vector: &[Path]) -> Vec<bool> {
    let (nx, ny) = (grid.nx, grid.ny);
    let mut wall = vec![false; nx * ny];
    for (a, b) in vector.iter().flat_map(|p| p.segments()) {
        let steps = (((b[0] - a[0]).hypot(b[1] - a[1]) / (grid.cell / 4.0)).ceil() as usize).max(1);
        for k in 0..=steps {
            let t = k as f64 / steps as f64;
            let (x, y) = ((a[0] + (b[0] - a[0]) * t) / grid.cell, (a[1] + (b[1] - a[1]) * t) / grid.cell);
            let (ix, iy) = (x.round(), y.round());
            if ix >= 0.0 && iy >= 0.0 && (ix as usize) < nx && (iy as usize) < ny {
                wall[iy as usize * nx + ix as usize] = true;
            }
        }
    }
    wall
}

/// Areas of heights the wall keeps apart, side by side only: the area each cell is in
/// (`usize::MAX` for none), and how many areas there are.
fn areas_apart(grid: &Grid, wall: &[bool]) -> (Vec<usize>, usize) {
    let (nx, ny) = (grid.nx, grid.ny);
    let full = |k: usize| grid.data[k] > 0.0;
    let mut label = vec![usize::MAX; nx * ny];
    let mut areas = 0;
    for start in 0..nx * ny {
        if !full(start) || wall[start] || label[start] != usize::MAX {
            continue;
        }
        let mut todo = vec![start];
        label[start] = areas;
        while let Some(k) = todo.pop() {
            for n in beside(k, nx, ny).into_iter().flatten() {
                if full(n) && !wall[n] && label[n] == usize::MAX {
                    label[n] = areas;
                    todo.push(n);
                }
            }
        }
        areas += 1;
    }
    (label, areas)
}

/// The wall's own cells go with an area beside them.
fn join_wall_cells(grid: &Grid, label: &mut [usize]) {
    let (nx, ny) = (grid.nx, grid.ny);
    let full = |k: usize| grid.data[k] > 0.0;
    loop {
        let mut changed = false;
        for k in 0..nx * ny {
            if full(k) && label[k] == usize::MAX {
                if let Some(l) = beside(k, nx, ny).into_iter().flatten().map(|n| label[n]).find(|l| *l != usize::MAX) {
                    label[k] = l;
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
}
