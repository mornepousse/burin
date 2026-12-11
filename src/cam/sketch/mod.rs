//! Sketch carving: a picture, or the 3D model seen from above, carved like a pencil drawing. Its
//! outlines become strokes that start and end fine, and its shadows hatching, crossed where they
//! are darkest. Burin's own: the strokes are found here from the picture's shades (crate::cam::photo).

use crate::cam::photo::{PhotoSource, Run, Shades};
use crate::geometry::geom::P;
use crate::model3d::relief::Grid;

mod hatching;
mod outlines;
mod runs;
#[cfg(test)]
mod tests;

use hatching::hatching;
use outlines::outlines;
use runs::thinned;

/// The largest side of the picture the strokes are looked for in, in pixels.
const LARGEST_SIDE_PIXELS: usize = 700;

/// How dark the 3D model looks from above, lit from the top left: level parts are white, the sides
/// away from the light dark. Its outlines are found from the way its surface faces.
pub(super) fn shades_of_model(grid: &Grid) -> Shades {
    let scale = (LARGEST_SIDE_PIXELS as f64 / grid.nx.max(grid.ny) as f64).min(1.0);
    let (w, h) = (((grid.nx as f64 * scale) as usize).max(2), ((grid.ny as f64 * scale) as usize).max(2));
    let (dx, dy) = ((grid.nx - 1) as f64 * grid.cell / (w - 1) as f64, (grid.ny - 1) as f64 * grid.cell / (h - 1) as f64);
    // Rows from the top, as a picture's are.
    let height: Vec<f32> = (0..w * h).map(|i| grid.sample((i % w) as f64 * dx, (h - 1 - i / w) as f64 * dy)).collect();
    let height = blurred(&height, w, h, 1.0);
    let at = |x: usize, y: usize| height[y * w + x] as f64;
    let slopes: Vec<[f64; 2]> = (0..w * h)
        .map(|i| {
            let (x, y) = (i % w, i / w);
            let (x0, x1) = (x.saturating_sub(1), (x + 1).min(w - 1));
            let (y0, y1) = (y.saturating_sub(1), (y + 1).min(h - 1));
            [(at(x1, y) - at(x0, y)) / ((x1 - x0) as f64 * dx), (at(x, y0) - at(x, y1)) / ((y1 - y0) as f64 * dy)]
        })
        .collect();
    // A low relief has the same shadows as a high one: its usual slope counts as 45 degrees.
    let mut steep: Vec<f64> = slopes.iter().map(|s| s[0].hypot(s[1])).filter(|s| *s > 1e-4).collect();
    steep.sort_by(f64::total_cmp);
    let usual = steep.get(steep.len() * 3 / 4).copied().unwrap_or(1.0);
    let light = [-0.5, 0.5, std::f64::consts::FRAC_1_SQRT_2];
    let mut dark = Vec::with_capacity(w * h);
    let (mut east, mut north) = (Vec::with_capacity(w * h), Vec::with_capacity(w * h));
    for s in slopes {
        let n = [-s[0] / usual, -s[1] / usual, 1.0];
        let length = (n[0] * n[0] + n[1] * n[1] + 1.0).sqrt();
        let lit = (n[0] * light[0] + n[1] * light[1] + n[2] * light[2]) / length;
        dark.push(((light[2] - lit) / light[2]).clamp(0.0, 1.0) as f32);
        east.push((n[0] / length) as f32);
        north.push((n[1] / length) as f32);
    }
    Shades { w, h, dark, faces: vec![east, north] }
}

/// Where the 3D model sits as a picture to carve: the whole job.
pub(super) fn model_source(grid: &Grid) -> ([f64; 2], [f64; 2]) {
    ([0.0, 0.0], [(grid.nx - 1) as f64 * grid.cell, (grid.ny - 1) as f64 * grid.cell])
}

/// The strokes to carve, in order: the outlines, each from the end nearer the last, then the hatching.
pub(super) fn strokes(src: &PhotoSource, shades: &Shades, depth: f64, spacing: f64, angle: f64, inside: &dyn Fn(P) -> bool) -> Vec<Run> {
    let [w, h] = src.size;
    if w <= 0.0 || h <= 0.0 || depth <= 0.0 || spacing <= 0.0 {
        return Vec::new();
    }
    let small = reduced(shades);
    let lines = outlines(src, &small, depth, spacing);
    let mut out = in_order(kept_inside(lines, inside));
    if src.hatching {
        for (turn, darker_than) in [(0.0, 0.28), (65.0, 0.52), (-30.0, 0.76)] {
            out.extend(hatching(src, &small, depth, spacing, angle + turn, darker_than, inside));
        }
    }
    out.into_iter().map(|r| thinned(r, spacing * 0.05, depth * 0.02)).collect()
}

/// Shades small enough to look for strokes in quickly.
fn reduced(s: &Shades) -> Shades {
    let scale = (LARGEST_SIDE_PIXELS as f64 / s.w.max(s.h) as f64).min(1.0);
    let (w, h) = (((s.w as f64 * scale) as usize).max(2), ((s.h as f64 * scale) as usize).max(2));
    let pick = |from: &[f32]| -> Vec<f32> {
        (0..w * h)
            .map(|i| {
                // The mean of the pixels it stands for.
                let (x0, y0) = ((i % w) * s.w / w, (i / w) * s.h / h);
                let (x1, y1) = (((i % w + 1) * s.w / w).max(x0 + 1), ((i / w + 1) * s.h / h).max(y0 + 1));
                let mut sum = 0.0;
                for y in y0..y1 {
                    sum += from[y * s.w + x0..y * s.w + x1].iter().sum::<f32>();
                }
                sum / ((x1 - x0) * (y1 - y0)) as f32
            })
            .collect()
    };
    Shades { w, h, dark: pick(&s.dark), faces: s.faces.iter().map(|f| pick(f)).collect() }
}

/// The parts of strokes within the chosen shapes.
fn kept_inside(runs: Vec<Run>, inside: &dyn Fn(P) -> bool) -> Vec<Run> {
    let mut out = Vec::new();
    for run in runs {
        for part in run.split(|(p, _)| !inside(*p)) {
            if part.len() > 1 {
                out.push(part.to_vec());
            }
        }
    }
    out
}

/// The strokes ordered so that each starts near where the last ended, turned round when that's nearer.
fn in_order(mut runs: Vec<Run>) -> Vec<Run> {
    let mut out = Vec::with_capacity(runs.len());
    let mut at = [0.0, 0.0];
    let far = |p: P, at: P| (p[0] - at[0]).hypot(p[1] - at[1]);
    while !runs.is_empty() {
        let mut best = (0, false, f64::MAX);
        for (k, r) in runs.iter().enumerate() {
            let (start, end) = (far(r[0].0, at), far(r[r.len() - 1].0, at));
            if start.min(end) < best.2 {
                best = (k, end < start, start.min(end));
            }
        }
        let mut run = runs.swap_remove(best.0);
        if best.1 {
            run.reverse();
        }
        at = run[run.len() - 1].0;
        out.push(run);
    }
    out
}

/// The distance between hatching lines when none is given: a groove, then as much wood.
pub fn spacing_for(depth: f64, tool_angle: f64) -> f64 {
    crate::cam::photo::spacing_for(depth, tool_angle) * 1.4
}

/// A picture made soft: each value becomes the mean of those around it, the nearer the weightier.
fn blurred(v: &[f32], w: usize, h: usize, sigma: f64) -> Vec<f32> {
    let reach = (sigma * 2.5).ceil() as isize;
    let weights: Vec<f32> = (-reach..=reach).map(|d| (-(d * d) as f64 / (2.0 * sigma * sigma)).exp() as f32).collect();
    let total: f32 = weights.iter().sum();
    let pass = |v: &[f32], step_x: isize, step_y: isize| -> Vec<f32> {
        (0..w * h)
            .map(|i| {
                let (x, y) = ((i % w) as isize, (i / w) as isize);
                let sum: f32 = (-reach..=reach)
                    .zip(&weights)
                    .map(|(d, k)| {
                        let (px, py) = ((x + d * step_x).clamp(0, w as isize - 1), (y + d * step_y).clamp(0, h as isize - 1));
                        v[py as usize * w + px as usize] * k
                    })
                    .sum();
                sum / total
            })
            .collect()
    };
    pass(&pass(v, 1, 0), 0, 1)
}
