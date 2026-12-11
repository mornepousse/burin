//! The 3D model as a solid in an STL file.

use crate::model3d::relief::Grid;

/// A triangle of a solid's surface: its three corners.
type Triangle = [[f32; 3]; 3];

/// A model's surface as a closed binary STL, with no more than about `most` squares of it.
pub fn stl_bytes(model: &Grid, most: usize) -> Vec<u8> {
    let stride = (((model.nx * model.ny) as f64 / most.max(1) as f64).sqrt().ceil() as usize).max(1);
    let columns: Vec<usize> = (0..model.nx).step_by(stride).collect();
    let rows: Vec<usize> = (0..model.ny).step_by(stride).collect();
    let bottom = model.data.iter().copied().filter(|z| z.is_finite()).fold(0.0f32, f32::min) - model.cell as f32;
    let mut triangles: Vec<Triangle> = Vec::new();
    top_and_bottom(model, &columns, &rows, bottom, &mut triangles);
    walls(model, &columns, &rows, bottom, &mut triangles);
    stl_of(&triangles)
}

/// The model's height at a place of its grid; nought where it has none.
fn height(model: &Grid, ix: usize, iy: usize) -> f32 {
    let z = model.data[ix + iy * model.nx];
    if z.is_finite() {
        z
    } else {
        0.0
    }
}

/// The point of the solid over a place of the model's grid, at height `z`.
fn corner(model: &Grid, ix: usize, iy: usize, z: f32) -> [f32; 3] {
    [(ix as f64 * model.cell) as f32, (iy as f64 * model.cell) as f32, z]
}

/// A square as two triangles.
fn square(triangles: &mut Vec<Triangle>, a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3]) {
    triangles.push([a, b, c]);
    triangles.push([a, c, d]);
}

/// The model's surface and the flat bottom under it, a square of each for each square of the grid kept.
fn top_and_bottom(model: &Grid, columns: &[usize], rows: &[usize], bottom: f32, triangles: &mut Vec<Triangle>) {
    for j in 1..rows.len() {
        for i in 1..columns.len() {
            let (x0, x1, y0, y1) = (columns[i - 1], columns[i], rows[j - 1], rows[j]);
            square(
                triangles,
                corner(model, x0, y0, height(model, x0, y0)),
                corner(model, x1, y0, height(model, x1, y0)),
                corner(model, x1, y1, height(model, x1, y1)),
                corner(model, x0, y1, height(model, x0, y1)),
            );
            square(
                triangles,
                corner(model, x0, y0, bottom),
                corner(model, x0, y1, bottom),
                corner(model, x1, y1, bottom),
                corner(model, x1, y0, bottom),
            );
        }
    }
}

/// The four walls that close the solid, from the bottom up to the surface along each side.
fn walls(model: &Grid, columns: &[usize], rows: &[usize], bottom: f32, triangles: &mut Vec<Triangle>) {
    let (first_x, last_x, first_y, last_y) = (columns[0], *columns.last().unwrap_or(&0), rows[0], *rows.last().unwrap_or(&0));
    for i in 1..columns.len() {
        let (x0, x1) = (columns[i - 1], columns[i]);
        square(
            triangles,
            corner(model, x0, first_y, bottom),
            corner(model, x1, first_y, bottom),
            corner(model, x1, first_y, height(model, x1, first_y)),
            corner(model, x0, first_y, height(model, x0, first_y)),
        );
        square(
            triangles,
            corner(model, x1, last_y, bottom),
            corner(model, x0, last_y, bottom),
            corner(model, x0, last_y, height(model, x0, last_y)),
            corner(model, x1, last_y, height(model, x1, last_y)),
        );
    }
    for j in 1..rows.len() {
        let (y0, y1) = (rows[j - 1], rows[j]);
        square(
            triangles,
            corner(model, last_x, y0, bottom),
            corner(model, last_x, y1, bottom),
            corner(model, last_x, y1, height(model, last_x, y1)),
            corner(model, last_x, y0, height(model, last_x, y0)),
        );
        square(
            triangles,
            corner(model, first_x, y1, bottom),
            corner(model, first_x, y0, bottom),
            corner(model, first_x, y0, height(model, first_x, y0)),
            corner(model, first_x, y1, height(model, first_x, y1)),
        );
    }
}

/// Triangles as a binary STL file.
fn stl_of(triangles: &[Triangle]) -> Vec<u8> {
    let mut out = Vec::with_capacity(84 + triangles.len() * 50);
    out.extend_from_slice(&[0u8; 80]);
    out.extend_from_slice(&(triangles.len() as u32).to_le_bytes());
    for triangle in triangles {
        out.extend_from_slice(&[0u8; 12]);
        for point in triangle {
            for v in point {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        out.extend_from_slice(&[0u8; 2]);
    }
    out
}
