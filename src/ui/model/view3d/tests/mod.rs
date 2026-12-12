//! Tests of the 3D view: what they share.

use super::order::picture_size;
use super::scene::{Scene, MODELING_PLANE_OPACITY};
use super::surface_picture::key_light;
use super::types::Hit;
use super::*;
use crate::model3d::relief::{CutIndex, Cutter, Grid, Sim, ToolKind, WALL};
use crate::model3d::render3d::{Baked, MOST_CROWDING, SHADE_CELLS};
use crate::ui::app::{App, Machined, Quality3d};
use egui::{pos2, vec2, Color32, Rect};
use std::sync::atomic::AtomicBool;

mod carved_surface;
mod light;
mod pictures;
mod projection;
mod sight;

/// Spots per side of a pixel on edges, in the sharpest picture.
#[cfg(test)]
const EDGE_SAMPLES: usize = 6;

/// The 3D view the tests look through: 700 points a side.
const TEST_VIEW: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(700.0, 700.0) };

/// A 10 by 10 job, half an inch thick, with `cut` setting the height of each cell.
fn surface(points: usize, cut: impl Fn(f64, f64) -> Option<f32>) -> Baked {
    let mut g = Grid::new(10.0, 10.0, points, 0.0);
    for y in 0..g.ny {
        for x in 0..g.nx {
            if let Some(z) = cut(x as f64 * g.cell, y as f64 * g.cell) {
                g.data[y * g.nx + x] = z;
            }
        }
    }
    Baked::new(&g, None, 0.0, 0.5, 10.0, 10.0)
}

/// A board that is plain wood right through, with no coats.
static PLAIN_BOARD: crate::model3d::layers::BoardLayers =
    crate::model3d::layers::BoardLayers { kind: crate::model3d::layers::LayerKind::Plain, coats: Vec::new() };

fn scene(baked: &Baked) -> Scene<'_> {
    Scene {
        proj: Projection::new(Camera::iso(), TEST_VIEW, 10.0, 10.0),
        baked,
        wood: None,
        solid: [200.0, 200.0, 200.0],
        layers: &PLAIN_BOARD,
        tags: None,
        machined: Machined::Material,
        fill: [255.0, 255.0, 255.0],
        palette: Vec::new(),
        light: KEY_LIGHT,
        quick: false,
        stop: None,
        plane: None,
    }
}

fn inside(x: f64, y: f64, lo: f64, hi: f64) -> bool {
    (lo..hi).contains(&x) && (lo..hi).contains(&y)
}

fn brightness_at(baked: &Baked, x: f32, y: f32) -> f32 {
    baked.brightness(x, y, baked.height(x, y))
}

/// A carve of the sample project.
fn carved_sample() -> App {
    let mut a = App::for_tests();
    a.load_sample();
    let all: Vec<usize> = (0..a.work.doc.toolpaths.len()).collect();
    a.preview(all);
    a.work.notices.message = None;
    a.finish_preview();
    a
}

/// A square cut with its walls along the grid, at a place that falls between the cells.
fn cut_pocket(kind: crate::model3d::relief::ToolKind, dia: f64, angle: f64, depth: f64) -> crate::model3d::relief::Sim {
    let mut sim = crate::model3d::relief::Sim::new(10.0, 10.0, 0.5, 250_000);
    let cutter = crate::model3d::relief::Cutter::new(kind, dia, angle, sim.grid.cell);
    // Rows that land exactly on y = 5, where the tests look, so that no scallop is in the way.
    let mut y = 3.0;
    while y < 7.0 {
        sim.cut_move(&cutter, &mut [], [3.037, y, -depth], [7.037, y, -depth], 0);
        y += 0.125;
    }
    sim
}

/// A straight wall running at an angle, its true place known at every point.
fn slanted_cut(depth: f32) -> (crate::model3d::relief::Sim, [f32; 2], [f32; 2]) {
    let mut sim = crate::model3d::relief::Sim::new(100.0, 100.0, 13.0, 1_000_000);
    let cutter = crate::model3d::relief::Cutter::new(crate::model3d::relief::ToolKind::EndMill, 3.0, 0.0, sim.grid.cell);
    let (a, b) = ([20.03f32, 31.07f32], [80.11f32, 57.41f32]);
    sim.cut_move(&cutter, &mut [], [a[0] as f64, a[1] as f64, depth as f64], [b[0] as f64, b[1] as f64, depth as f64], 0);
    (sim, a, b)
}
