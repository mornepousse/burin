//! Embossing: a model flattened to a low relief that keeps its slopes.

use crate::model3d::relief::Grid;

/// The scale the Emboss form starts at, as a share of the model's height (and no smoothing).
pub(super) const EMBOSS_SCALE: f64 = 0.1;
/// The least emboss scale, a share of the model's height: 1% (`slider / 100 × 0.49 + 0.01`).
pub const EMBOSS_SCALE_LEAST: f64 = 0.01;
/// The most emboss scale, a share of the model's height: 50%.
pub const EMBOSS_SCALE_MOST: f64 = 0.5;
/// The smoothness picks between four grids a third apart.
const EMBOSS_SMOOTH_STEP: f64 = 1.0 / 3.0;
/// Each smoother grid is the one before averaged over 7 by 7 cells, all weighing the same.
const EMBOSS_BOX: usize = 7;
/// A surface's slope is taken across 2.001 cells, one less for each missing neighbour.
const EMBOSS_SPAN: f64 = 2.001;

/// The Emboss form: the height as a share of the model's, and how much the detail is smoothed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EmbossForm {
    pub scale: f64,
    pub smoothness: f64,
}

impl Default for EmbossForm {
    fn default() -> Self {
        EmbossForm { scale: EMBOSS_SCALE, smoothness: 0.0 }
    }
}

/// The four grids prepared: at each place holding something, how
/// upright the surface is there, the up part of its normal (the dot product with
/// (0, 0, 1)), then that averaged three times over 7 by 7 cells. `None` where there's nothing, and
/// along the grid's edge, where the slope can't be taken.
pub fn emboss_grids(h: &Grid) -> [Vec<Option<f32>>; 4] {
    let g0 = upright_shares(h);
    let g1 = box_averaged(&g0, &g0, h.nx, h.ny);
    let g2 = box_averaged(&g1, &g0, h.nx, h.ny);
    let g3 = box_averaged(&g2, &g0, h.nx, h.ny);
    [g0, g1, g2, g3]
}

/// How upright the surface is at each place holding something: the up part of its normal.
/// `None` where there's nothing, and along the grid's edge, where the slope can't be taken.
fn upright_shares(h: &Grid) -> Vec<Option<f32>> {
    let (nx, ny, cell) = (h.nx, h.ny, h.cell);
    let held = |ix: usize, iy: usize| h.data[iy * nx + ix] != 0.0;
    let mut g0 = vec![None; nx * ny];
    for iy in 1..ny.saturating_sub(1) {
        for ix in 1..nx.saturating_sub(1) {
            if !held(ix, iy) {
                continue;
            }
            let here = h.data[iy * nx + ix] as f64;
            let side = |jx: usize, jy: usize, span: &mut f64| -> f64 {
                if held(jx, jy) {
                    h.data[jy * nx + jx] as f64
                } else {
                    *span -= cell;
                    here
                }
            };
            let mut sx = cell * EMBOSS_SPAN;
            let (l, r) = (side(ix - 1, iy, &mut sx), side(ix + 1, iy, &mut sx));
            let mut sy = cell * EMBOSS_SPAN;
            let (d, u) = (side(ix, iy - 1, &mut sy), side(ix, iy + 1, &mut sy));
            // The normal is the cross product of (sx, 0, r - l) and (0, sy, u - d).
            let n = [-(r - l) * sy, -sx * (u - d), sx * sy];
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            if len > 0.0 {
                g0[iy * nx + ix] = Some((n[2] / len) as f32);
            }
        }
    }
    g0
}

/// The grid `g` averaged over 7 by 7 cells, at the places where `held` has something.
fn box_averaged(g: &[Option<f32>], held: &[Option<f32>], nx: usize, ny: usize) -> Vec<Option<f32>> {
    let reach = (EMBOSS_BOX / 2) as isize;
    let mut out = vec![None; nx * ny];
    for iy in 0..ny {
        for ix in 0..nx {
            if held[iy * nx + ix].is_none() {
                continue;
            }
            let (mut sum, mut n) = (0.0f32, 0.0f32);
            for dy in -reach..=reach {
                for dx in -reach..=reach {
                    let (jx, jy) = (ix as isize + dx, iy as isize + dy);
                    if jx < 0 || jy < 0 || jx >= nx as isize || jy >= ny as isize {
                        continue;
                    }
                    // Inside the grid, a place with nothing counts as 0.
                    sum += g[jy as usize * nx + jx as usize].unwrap_or(0.0);
                    n += 1.0;
                }
            }
            out[iy * nx + ix] = Some(sum / n);
        }
    }
    out
}

/// The embossed heights: the two grids either side of the smoothness, mixed,
/// times the scale and the model's height from its lowest to its highest point.
pub fn emboss_heights(grids: &[Vec<Option<f32>>; 4], like: &Grid, form: EmbossForm, lowest: f64, highest: f64) -> Grid {
    let s = form.smoothness.clamp(0.0, 1.0);
    let k = ((s / EMBOSS_SMOOTH_STEP) as usize).min(2);
    let frac = ((s - k as f64 * EMBOSS_SMOOTH_STEP) / EMBOSS_SMOOTH_STEP).clamp(0.0, 1.0) as f32;
    let scale = form.scale.clamp(EMBOSS_SCALE_LEAST, EMBOSS_SCALE_MOST) as f32;
    let range = (highest - lowest) as f32;
    let data = (0..like.data.len())
        .map(|i| match (grids[k][i], grids[k + 1][i]) {
            (Some(a), Some(b)) => (a + (b - a) * frac) * scale * range,
            _ => 0.0,
        })
        .collect();
    Grid { data, ..like.clone() }
}
