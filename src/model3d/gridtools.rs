//! What the Model menu's tools work out on a grid of heights: embossing, a tile repeated as a
//! texture, a vector turned or spun, draft added to walls, slices, a ball's offset, smoothing, the
//! outline of where a grid stands, a grid split in two by a vector.

use crate::geom::{Field, Path, P};
use crate::i18n::tr;
use crate::model3d::relief::{self, Grid, HeightMap};
use std::sync::Arc;

/// The scale the Emboss form starts at, as a share of the model's height (and no smoothing).
const EMBOSS_SCALE: f64 = 0.1;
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

/// The texture's settings are percentages of the tile (100), and all start at 0. The least
/// spacing, in percent: the tiles then overlap.
pub const TEXTURE_SPACING_LEAST: f64 = -99.9;
/// The most spacing, and the most shift of every other row or column (from 0), in percent.
pub const TEXTURE_MOST: f64 = 100.0;
/// Burin's own limit: how many overlapping tiles one place looks at each way, so a spacing near
/// -99.9% (a thousand tiles over each other) stays quick.
const TEXTURE_MOST_OVERLAP: i64 = 16;

/// The profile is sampled every cell divided by this.
const TURN_SAMPLES_PER_CELL: f64 = 3.0;

/// The largest draft angle worked out.
pub const DRAFT_MOST: f64 = 65.0;
/// How far past the model's height the draft reaches.
pub const DRAFT_REACH: f64 = 1.01;

/// What's left over must be more than this for one more slice.
const SLICE_LEFT_OVER: f64 = 1e-5;

/// A model isn't cut in more slices than this.
pub const MOST_SLICES: usize = 200;

/// How far the softening reaches, in model cells. **Estimated.**
const SMOOTH_REACH: usize = 3;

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

/// The Create Texture Area form: spacing and shift each way in percent of the tile, and how each
/// of the four tiles in a group of two by two is mirrored (0 none, 1 left to right, 2 top to
/// bottom, 3 both), from the lower left one, the tile itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextureForm {
    pub spacing: [f64; 2],
    pub shift: [f64; 2],
    pub mirror: [u8; 4],
}

impl TextureForm {
    /// Kept within the limits.
    pub fn clamped(self) -> TextureForm {
        TextureForm {
            spacing: self.spacing.map(|v| v.clamp(TEXTURE_SPACING_LEAST, TEXTURE_MOST)),
            shift: self.shift.map(|v| v.clamp(0.0, TEXTURE_MOST)),
            mirror: self.mirror.map(|m| m % 4),
        }
    }
}

impl Default for TextureForm {
    fn default() -> Self {
        TextureForm { spacing: [0.0; 2], shift: [0.0; 2], mirror: [0; 4] }
    }
}

/// The four grids prepared: at each place holding something, how
/// upright the surface is there, the up part of its normal (the dot product with
/// (0, 0, 1)), then that averaged three times over 7 by 7 cells. `None` where there's nothing, and
/// along the grid's edge, where the slope can't be taken.
pub fn emboss_grids(h: &Grid) -> [Vec<Option<f32>>; 4] {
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
    let smooth = |g: &[Option<f32>]| -> Vec<Option<f32>> {
        let reach = (EMBOSS_BOX / 2) as isize;
        let mut out = vec![None; nx * ny];
        for iy in 0..ny {
            for ix in 0..nx {
                if g0[iy * nx + ix].is_none() {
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
    };
    let g1 = smooth(&g0);
    let g2 = smooth(&g1);
    let g3 = smooth(&g2);
    [g0, g1, g2, g3]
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

/// A tile repeated over a grid like `tile`, inside `mask` (one flag per cell). The tile is the
/// part of `tile` holding something, cut to its box first. Rows go up from `lo`,
/// each tile `1 + spacing` of its size from the last; every other row moves along by the X shift,
/// and every other column up by the Y shift. Where tiles overlap the highest wins.
pub fn texture_grid(tile: &Grid, form: TextureForm, lo: P, mask: &[bool]) -> Option<Grid> {
    let f = form.clamped();
    let (nx, ny, cell) = (tile.nx, tile.ny, tile.cell);
    let held = |ix: usize, iy: usize| tile.data[iy * nx + ix] != 0.0;
    let cols: Vec<usize> = (0..nx).filter(|&ix| (0..ny).any(|iy| held(ix, iy))).collect();
    let rows: Vec<usize> = (0..ny).filter(|&iy| (0..nx).any(|ix| held(ix, iy))).collect();
    let (&x0, &x1, &y0, &y1) = (cols.first()?, cols.last()?, rows.first()?, rows.last()?);
    let (tw, th) = ((x1 - x0 + 1) as f64 * cell, (y1 - y0 + 1) as f64 * cell);
    let (sx, sy) = (tw * (1.0 + f.spacing[0] / 100.0), th * (1.0 + f.spacing[1] / 100.0));
    let (shx, shy) = (tw * f.shift[0] / 100.0, th * f.shift[1] / 100.0);
    // The tile's own height at a place inside it, mirrored as asked.
    let at = |u: f64, v: f64, mirror: u8| -> f32 {
        let u = if mirror & 1 == 1 { tw - u } else { u };
        let v = if mirror & 2 == 2 { th - v } else { v };
        let ix = x0 + ((u / cell).floor().max(0.0) as usize).min(x1 - x0);
        let iy = y0 + ((v / cell).floor().max(0.0) as usize).min(y1 - y0);
        tile.data[iy * nx + ix]
    };
    let mut out = Grid { nx, ny, cell, data: vec![0.0; nx * ny] };
    for iy in 0..ny {
        for ix in 0..nx {
            if !mask[iy * nx + ix] {
                continue;
            }
            let (x, y) = (ix as f64 * cell - lo[0], iy as f64 * cell - lo[1]);
            let mut best: Option<f32> = None;
            // Rows that may reach this place; the X shift moves the odd ones along.
            let r_top = (y / sy).floor() as i64;
            let reach_r = ((th / sy).ceil() as i64).clamp(1, TEXTURE_MOST_OVERLAP);
            for r in (r_top - reach_r..=r_top + 1).rev() {
                let row_x = if r.rem_euclid(2) == 1 { shx } else { 0.0 };
                let c_top = ((x - row_x) / sx).floor() as i64;
                let reach_c = ((tw / sx).ceil() as i64).clamp(1, TEXTURE_MOST_OVERLAP);
                for c in (c_top - reach_c..=c_top + 1).rev() {
                    let col_y = if c.rem_euclid(2) == 1 { shy } else { 0.0 };
                    let (u, v) = (x - row_x - c as f64 * sx, y - col_y - r as f64 * sy);
                    if !(0.0..tw).contains(&u) || !(0.0..th).contains(&v) {
                        continue;
                    }
                    let k = (c.rem_euclid(2) + 2 * r.rem_euclid(2)) as usize;
                    let h = at(u, v, f.mirror[k]);
                    if h != 0.0 {
                        best = Some(best.map_or(h, |b| b.max(h)));
                    }
                }
            }
            out.data[iy * nx + ix] = best.unwrap_or(0.0);
        }
    }
    Some(out)
}

/// The shape made by turning a vector about the line between its ends, or spinning it about its left end.
pub fn turned_grid(path: &Path, turn: bool, width: f64, height: f64, points: usize) -> Result<Grid, String> {
    let mut g = Grid::new(width, height, points, 0.0);
    let (Some(&first), Some(&last)) = (path.pts.first(), path.pts.last()) else {
        return Err(tr("Select a vector to turn or spin.").into());
    };
    let (mut start, mut end) = (first, last);
    let mut route = path.clone();
    if !turn && start[0] > end[0] {
        std::mem::swap(&mut start, &mut end);
        route.pts.reverse();
    }
    let length = (end[0] - start[0]).hypot(end[1] - start[1]);
    if length <= 2.0 * g.cell {
        return Err(tr("The vector's ends are too close together to turn or spin it.").into());
    }
    let (table, length) = profile_of(&route, start, end, g.cell / TURN_SAMPLES_PER_CELL);
    let (ax, ay) = ((end[0] - start[0]) / length, (end[1] - start[1]) / length);
    for iy in 0..g.ny {
        for ix in 0..g.nx {
            let p = [ix as f64 * g.cell, iy as f64 * g.cell];
            let (dx, dy) = (p[0] - start[0], p[1] - start[1]);
            let h = if turn {
                let along = dx * ax + dy * ay;
                if !(0.0..=length).contains(&along) {
                    continue;
                }
                let away = dy * ax - dx * ay;
                let r = profile_at(&table, along / length).abs();
                if r * r > away * away {
                    (r * r - away * away).sqrt()
                } else {
                    continue;
                }
            } else {
                let rho = dx.hypot(dy);
                if rho > length {
                    continue;
                }
                profile_at(&table, rho / length)
            };
            if h > 0.0 {
                g.data[iy * g.nx + ix] = h as f32;
            }
        }
    }
    Ok(g)
}

/// A vector read as a profile along the line between its ends: its offset from that line every `step`.
fn profile_of(path: &Path, start: P, end: P, step: f64) -> (Vec<f64>, f64) {
    let length = (end[0] - start[0]).hypot(end[1] - start[1]);
    let (ax, ay) = ((end[0] - start[0]) / length.max(crate::geom::NIL), (end[1] - start[1]) / length.max(crate::geom::NIL));
    let local = |p: P| ((p[0] - start[0]) * ax + (p[1] - start[1]) * ay, (p[1] - start[1]) * ax - (p[0] - start[0]) * ay);
    let pts: Vec<(f64, f64)> = path.pts.iter().map(|p| local(*p)).collect();
    let n = ((length / step).ceil() as usize).max(1);
    let table = (0..=n)
        .map(|i| {
            let x = length * i as f64 / n as f64;
            let mut best: Option<f64> = None;
            for w in pts.windows(2) {
                let ((x0, y0), (x1, y1)) = (w[0], w[1]);
                if (x0 - x) * (x1 - x) <= 0.0 && (x1 - x0).abs() > crate::geom::NIL {
                    let y = y0 + (y1 - y0) * (x - x0) / (x1 - x0);
                    if best.is_none_or(|b| y.abs() > b.abs()) {
                        best = Some(y);
                    }
                }
            }
            best.unwrap_or(0.0)
        })
        .collect();
    (table, length)
}

/// The profile at a share of its length, blended between samples.
fn profile_at(table: &[f64], t: f64) -> f64 {
    let n = table.len() - 1;
    let f = t.clamp(0.0, 1.0) * n as f64;
    let i = (f as usize).min(n.saturating_sub(1));
    let k = f - i as f64;
    table[i] + (table[(i + 1).min(n)] - table[i]) * k
}

/// The model with draft added: walls sloped `angle` degrees from upright.
pub fn draft_grid(grid: &Grid, angle: f64) -> Grid {
    let (lo, hi) = grid.data.iter().filter(|h| **h > 0.0).fold((f32::MAX, 0.0f32), |(l, h), v| (l.min(*v), h.max(*v)));
    if angle <= 0.0 || angle > DRAFT_MOST || hi <= lo {
        return grid.clone();
    }
    let t = angle.to_radians().tan();
    let reach = t * (hi - lo) as f64 * DRAFT_REACH;
    let (nx, ny, cell) = (grid.nx, grid.ny, grid.cell);
    let span = (reach / cell + 0.5) as i32 + 1;
    let mut cone = Vec::new();
    for dy in -span..=span {
        for dx in -span..=span {
            let r = (dx as f64).hypot(dy as f64) * cell;
            if r <= reach {
                cone.push((dx, dy, (r / t) as f32));
            }
        }
    }
    let mut out = grid.clone();
    let threads = crate::platform::threads(false);
    let rows_per = ny.div_ceil(threads).max(1);
    crate::platform::scope(|s| {
        for (ci, chunk) in out.data.chunks_mut(nx * rows_per).enumerate() {
            let cone = &cone;
            s.spawn(move || {
                for (r, row) in chunk.chunks_mut(nx).enumerate() {
                    let y = (ci * rows_per + r) as i32;
                    for (x, v) in row.iter_mut().enumerate() {
                        let mut best = f32::MIN;
                        for (dx, dy, drop) in cone {
                            let (px, py) = (x as i32 + dx, y + dy);
                            if px < 0 || py < 0 || px as usize >= nx || py as usize >= ny {
                                continue;
                            }
                            let h = grid.data[py as usize * nx + px as usize];
                            if h > 0.0 {
                                best = best.max(h - drop);
                            }
                        }
                        if best >= lo && best <= hi {
                            *v = best;
                        }
                    }
                }
            });
        }
    });
    out
}

/// Where each slice starts and ends when the boards differ: in order from the bottom, the last one
/// over again up to the top.
pub fn board_bands(low: f64, high: f64, boards: &[f64]) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    let mut at = low;
    for k in 0..MOST_SLICES {
        let Some(thick) = boards.get(k).or(boards.last()).copied().filter(|t| *t > SLICE_LEFT_OVER) else { return Vec::new() };
        if high - at <= SLICE_LEFT_OVER {
            break;
        }
        out.push((at, at + thick));
        at += thick;
    }
    out
}

/// Where each slice starts and ends, from the model's lowest and highest points.
pub fn slice_bands(low: f64, high: f64, thickness: f64) -> Vec<(f64, f64)> {
    if thickness <= 0.0 || high <= low {
        return Vec::new();
    }
    let mut n = ((high - low) / thickness) as usize;
    if (high - low) - n as f64 * thickness > SLICE_LEFT_OVER {
        n += 1;
    }
    (0..n).map(|i| (low + i as f64 * thickness, low + (i + 1) as f64 * thickness)).collect()
}

/// One slice of a height grid: every place at or above `bottom`, as `min(h, top) - bottom`.
pub fn slice_of(grid: &Grid, bottom: f64, top: f64) -> Grid {
    let (b, t) = (bottom as f32, top as f32);
    Grid { data: grid.data.iter().map(|h| if *h > 0.0 && *h >= b { h.min(t) - b } else { 0.0 }).collect(), ..grid.clone() }
}

/// A height grid offset by `d` the way a ball of that radius would see it: outward (`d > 0`) every place gets the
/// highest `h + sqrt(d² - r²)` of the heights within `d`, and grows by `d` round its edge; inward (`d < 0`) every
/// place with heights gets the lowest `h - sqrt(d² - r²)`, nothing counting as 0, and what goes down to 0 or under
/// becomes nothing.
pub fn offset_grid(grid: &Grid, d: f64) -> Grid {
    let reach = d.abs();
    let (nx, ny, cell) = (grid.nx, grid.ny, grid.cell);
    let span = (reach / cell + 0.5) as i32 + 1;
    let mut ball = Vec::new();
    for dy in -span..=span {
        for dx in -span..=span {
            let r = (dx as f64).hypot(dy as f64) * cell;
            if r <= reach {
                ball.push((dx, dy, (reach * reach - r * r).max(0.0).sqrt() as f32));
            }
        }
    }
    let outward = d > 0.0;
    let mut out = grid.clone();
    let threads = crate::platform::threads(false);
    let rows_per = ny.div_ceil(threads).max(1);
    crate::platform::scope(|s| {
        for (ci, chunk) in out.data.chunks_mut(nx * rows_per).enumerate() {
            let ball = &ball;
            s.spawn(move || {
                for (r, row) in chunk.chunks_mut(nx).enumerate() {
                    let y = (ci * rows_per + r) as i32;
                    for (x, v) in row.iter_mut().enumerate() {
                        let here = grid.data[y as usize * nx + x];
                        if !outward && here <= 0.0 {
                            continue;
                        }
                        let mut best = if outward { 0.0f32 } else { f32::MAX };
                        for (dx, dy, lift) in ball {
                            let (px, py) = (x as i32 + dx, y + dy);
                            if px < 0 || py < 0 || px as usize >= nx || py as usize >= ny {
                                continue;
                            }
                            let h = grid.data[py as usize * nx + px as usize];
                            if outward {
                                if h > 0.0 {
                                    best = best.max(h + lift);
                                }
                            } else {
                                best = best.min(h - lift);
                            }
                        }
                        *v = best.max(0.0);
                    }
                }
            });
        }
    });
    out
}

/// Softens a height grid: each cell mixed with the average round it, by `blend` from 0 to 1.
pub fn smoothed(grid: &Grid, blend: f64, keep_empty: bool) -> Grid {
    let (nx, ny, r) = (grid.nx, grid.ny, SMOOTH_REACH as isize);
    let mut out = grid.clone();
    let blend = blend.clamp(0.0, 1.0) as f32;
    for iy in 0..ny {
        for ix in 0..nx {
            let here = grid.data[iy * nx + ix];
            if keep_empty && here <= 0.0 {
                continue;
            }
            let (mut sum, mut n) = (0.0f32, 0.0f32);
            for dy in -r..=r {
                for dx in -r..=r {
                    let (x, y) = (ix as isize + dx, iy as isize + dy);
                    if x >= 0 && y >= 0 && (x as usize) < nx && (y as usize) < ny {
                        sum += grid.data[y as usize * nx + x as usize];
                        n += 1.0;
                    }
                }
            }
            out.data[iy * nx + ix] = here * (1.0 - blend) + sum / n * blend;
        }
    }
    out
}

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

/// Which part of a component's grid each cell goes to when a vector splits it: inside and outside a closed
/// vector, or the two sides of an open one, which counts as a wall. `None` unless both parts hold heights.
pub fn split_parts(grid: &Grid, vector: &[Path]) -> Option<Vec<Option<bool>>> {
    let (nx, ny) = (grid.nx, grid.ny);
    let full = |k: usize| grid.data[k] > 0.0;
    let parts: Vec<Option<bool>> = if vector.iter().all(|p| p.closed) {
        let inside = relief::raster_mask(vector, nx, ny, grid.cell);
        (0..nx * ny).map(|k| full(k).then_some(inside[k])).collect()
    } else {
        // The vector's cells, close enough together that nothing gets past on a side.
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
        // Areas of heights the wall keeps apart, side by side only.
        let mut label = vec![usize::MAX; nx * ny];
        let mut areas = 0;
        for start in 0..nx * ny {
            if !full(start) || wall[start] || label[start] != usize::MAX {
                continue;
            }
            let mut todo = vec![start];
            label[start] = areas;
            while let Some(k) = todo.pop() {
                let (x, y) = (k % nx, k / nx);
                let near = [(x > 0).then(|| k - 1), (x + 1 < nx).then(|| k + 1), (y > 0).then(|| k - nx), (y + 1 < ny).then(|| k + nx)];
                for n in near.into_iter().flatten() {
                    if full(n) && !wall[n] && label[n] == usize::MAX {
                        label[n] = areas;
                        todo.push(n);
                    }
                }
            }
            areas += 1;
        }
        if areas != 2 {
            return None;
        }
        // The wall's own cells go with an area beside them.
        loop {
            let mut changed = false;
            for k in 0..nx * ny {
                if full(k) && label[k] == usize::MAX {
                    let (x, y) = (k % nx, k / nx);
                    let near = [(x > 0).then(|| k - 1), (x + 1 < nx).then(|| k + 1), (y > 0).then(|| k - nx), (y + 1 < ny).then(|| k + nx)];
                    if let Some(l) = near.into_iter().flatten().map(|n| label[n]).find(|l| *l != usize::MAX) {
                        label[k] = l;
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
        label.iter().map(|l| (*l != usize::MAX).then_some(*l == 0)).collect()
    };
    let has = |side: bool| parts.contains(&Some(side));
    (has(true) && has(false)).then_some(parts)
}

/// The model's height along the line from `a` to `b`, as an open line drawn on it: each height
/// stands off the line to its left, so the section reads upright when the line goes left to
/// right. Burin's choice of where to draw it.
pub fn section_path(grid: &Grid, a: P, b: P) -> Option<Path> {
    let len = (b[0] - a[0]).hypot(b[1] - a[1]);
    if len < crate::geom::SAME {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Emboss: flat tops come out at the full scaled height, slopes lower, nothing stays nothing,
    /// and smoothing blurs the detail by averaging over 7 by 7 cells.
    #[test]
    fn emboss_follows_the_slopes() {
        let mut g = Grid::new(10.0, 10.0, 10_000, 0.0);
        for iy in 0..g.ny {
            for ix in 0..g.nx {
                let (x, y) = (ix as f64 * g.cell, iy as f64 * g.cell);
                // A flat-topped plateau 1 high from x = 3 to 7, with ramps on both sides down to 0.2.
                if (2.0..8.0).contains(&x) && (2.0..8.0).contains(&y) {
                    let ramp = ((x - 2.0).min(8.0 - x)).min(1.0);
                    g.data[iy * g.nx + ix] = (0.2 + 0.8 * ramp) as f32;
                }
            }
        }
        let grids = emboss_grids(&g);
        let flat = grids[0][(50.0 / g.cell * 0.1) as usize * g.nx + (5.0 / g.cell) as usize];
        assert!((flat.unwrap() - 1.0).abs() < 1e-5, "flat: upright normal");
        let out = emboss_heights(&grids, &g, EmbossForm::default(), 0.0, 1.0);
        let top = out.sample(5.0, 5.0);
        assert!((top - EMBOSS_SCALE as f32).abs() < 1e-4, "{top}");
        assert!(out.sample(2.5, 5.0) < top, "a slope comes out lower");
        assert_eq!(out.sample(0.5, 0.5), 0.0, "nothing stays nothing");
        // Fully smoothed, the sharp change at the ramp's foot is spread out.
        let soft = emboss_heights(&grids, &g, EmbossForm { scale: EMBOSS_SCALE, smoothness: 1.0 }, 0.0, 1.0);
        let step = |o: &Grid| (o.sample(2.95, 5.0) - o.sample(3.05, 5.0)).abs();
        assert!(step(&soft) < step(&out));
        // Halfway between two grids mixes them evenly.
        let half = emboss_heights(&grids, &g, EmbossForm { scale: 0.5, smoothness: 0.5 }, 0.0, 1.0);
        let i = (5.0 / g.cell) as usize * g.nx + (2.6 / g.cell) as usize;
        let want = (grids[1][i].unwrap() + grids[2][i].unwrap()) / 2.0 * 0.5;
        assert!((half.data[i] - want).abs() < 1e-5);
    }

    /// A tile 1 wide and 2 tall at the job's corner, climbing from left to right, on a 10 by 10 job.
    fn ramp_tile() -> Grid {
        let mut g = Grid::new(10.0, 10.0, 40_000, 0.0);
        for iy in 0..g.ny {
            for ix in 0..g.nx {
                let (x, y) = (ix as f64 * g.cell, iy as f64 * g.cell);
                if x < 1.0 && y < 2.0 {
                    g.data[iy * g.nx + ix] = (0.1 + x) as f32;
                }
            }
        }
        g
    }

    #[test]
    fn a_texture_repeats_the_tile_with_spacing_shift_and_mirrors() {
        let tile = ramp_tile();
        let all = vec![true; tile.nx * tile.ny];
        let plain = texture_grid(&tile, TextureForm::default(), [0.0, 0.0], &all).unwrap();
        // Touching tiles: the same climb every 1 across and every 2 up.
        assert!((plain.sample(3.5, 5.0) - plain.sample(0.5, 1.0)).abs() < 0.03);
        assert!(plain.sample(3.95, 0.5) > plain.sample(3.05, 0.5) + 0.5, "each tile climbs left to right");
        // 100% spacing leaves a gap as wide as the tile.
        let spaced = texture_grid(&tile, TextureForm { spacing: [100.0, 0.0], ..Default::default() }, [0.0, 0.0], &all).unwrap();
        assert_eq!(spaced.sample(1.5, 1.0), 0.0, "a gap");
        assert!(spaced.sample(2.5, 1.0) > 0.0, "the next tile");
        // A 50% X shift moves every other row along by half the tile.
        let shifted = texture_grid(&tile, TextureForm { shift: [50.0, 0.0], ..Default::default() }, [0.0, 0.0], &all).unwrap();
        assert!(
            (shifted.sample(0.75, 3.0) - plain.sample(0.25, 3.0)).abs() < 0.03,
            "{} {}",
            shifted.sample(0.75, 3.0),
            plain.sample(0.25, 3.0)
        );
        // The lower right tile of each group mirrored left to right climbs the other way.
        let mirrored = texture_grid(&tile, TextureForm { mirror: [0, 1, 0, 0], ..Default::default() }, [0.0, 0.0], &all).unwrap();
        assert!(mirrored.sample(1.05, 0.5) > mirrored.sample(1.95, 0.5) + 0.5);
        assert!(mirrored.sample(2.95, 0.5) > mirrored.sample(2.05, 0.5) + 0.5, "the next group is as the tile");
        // Overlapping tiles keep the highest.
        let packed = texture_grid(&tile, TextureForm { spacing: [-50.0, 0.0], ..Default::default() }, [0.0, 0.0], &all).unwrap();
        assert!(packed.sample(0.9, 0.5) >= plain.sample(0.9, 0.5) - 0.03);
        // Out of range values are kept within the limits.
        let f = TextureForm { spacing: [-500.0, 300.0], shift: [-5.0, 140.0], mirror: [4, 5, 6, 7] }.clamped();
        assert_eq!(f.spacing, [TEXTURE_SPACING_LEAST, TEXTURE_MOST]);
        assert_eq!(f.shift, [0.0, TEXTURE_MOST]);
        assert_eq!(f.mirror, [0, 1, 2, 3]);
    }

    #[test]
    fn spinning_and_turning_a_triangle() {
        let tri = Path { pts: vec![[5.0, 5.0], [6.0, 5.5], [7.0, 5.0]], closed: false };
        let spun = turned_grid(&tri, false, 10.0, 10.0, 160_000).unwrap();
        assert!((spun.sample(6.0, 5.0) - 0.5).abs() < 0.01, "1 from the left end: the top");
        assert!((spun.sample(5.0, 6.0) - 0.5).abs() < 0.01, "any way round");
        assert!((spun.sample(5.5, 5.0) - 0.25).abs() < 0.01);
        assert_eq!(spun.sample(7.6, 5.0), 0.0, "nothing past its length");
        // Drawn right to left, it still spins about its left end.
        let back = Path { pts: tri.pts.iter().rev().cloned().collect(), closed: false };
        let again = turned_grid(&back, false, 10.0, 10.0, 160_000).unwrap();
        assert!((again.sample(6.0, 5.0) - spun.sample(6.0, 5.0)).abs() < 0.01 || again.sample(6.0, 5.0) > 0.0);
        let turned = turned_grid(&tri, true, 10.0, 10.0, 160_000).unwrap();
        assert!((turned.sample(6.0, 5.0) - 0.5).abs() < 0.01, "on the line: the radius");
        assert!((turned.sample(6.0, 5.3) - 0.4).abs() < 0.02, "a round cross-section: {}", turned.sample(6.0, 5.3));
        assert_eq!(turned.sample(6.0, 5.6), 0.0);
        assert_eq!(turned.sample(4.5, 5.0), 0.0, "nothing past the ends");
        let short = Path { pts: vec![[5.0, 5.0], [5.01, 5.0]], closed: false };
        assert!(turned_grid(&short, true, 10.0, 10.0, 160_000).is_err());
    }

    #[test]
    fn draft_slopes_the_walls_down_to_the_lowest_point() {
        // A block 0.5 high on a base 0.1 high.
        let mut g = Grid::new(10.0, 10.0, 40_000, 0.0);
        for iy in 0..g.ny {
            for ix in 0..g.nx {
                let (x, y) = (ix as f64 * g.cell, iy as f64 * g.cell);
                let base = if (1.0..=9.0).contains(&x) && (1.0..=9.0).contains(&y) { 0.1 } else { 0.0 };
                let block = if (4.0..=6.0).contains(&x) && (4.0..=6.0).contains(&y) { 0.5 } else { base };
                g.data[iy * g.nx + ix] = block;
            }
        }
        let d = draft_grid(&g, 45.0);
        assert!((d.sample(5.0, 5.0) - 0.5).abs() < 1e-3, "the top stays");
        // 45 degrees: 0.2 out from the wall it has come down 0.2.
        assert!((d.sample(6.2, 5.0) - 0.3).abs() < 0.03, "{}", d.sample(6.2, 5.0));
        assert!((d.sample(7.0, 5.0) - 0.1).abs() < 1e-3, "down to the base");
        assert_eq!(d.sample(0.5, 0.5), 0.0, "nothing below the lowest point is made");
        assert_eq!(draft_grid(&g, 0.0).data, g.data);
        assert_eq!(draft_grid(&g, 70.0).data, g.data, "over 65 degrees isn't worked out");
    }

    #[test]
    fn slices_cover_the_model_from_its_lowest_point() {
        assert_eq!(slice_bands(0.0, 1.0, 0.5), vec![(0.0, 0.5), (0.5, 1.0)], "exactly two");
        let b = slice_bands(0.2, 1.0, 0.3);
        assert_eq!(b.len(), 3, "one more for what's left: {b:?}");
        assert!((b[2].0 - 0.8).abs() < 1e-9);
        assert!(slice_bands(0.0, 1.0, 0.0).is_empty());
        // Boards of their own thicknesses, the last one over again.
        assert_eq!(board_bands(0.0, 1.0, &[0.5, 0.25]), vec![(0.0, 0.5), (0.5, 0.75), (0.75, 1.0)]);
        assert_eq!(board_bands(0.0, 1.0, &[0.75]).len(), 2);
        assert!(board_bands(0.0, 1.0, &[0.5, 0.0]).is_empty() && board_bands(0.0, 1.0, &[]).is_empty());
        let mut g = Grid::new(2.0, 2.0, 400, 0.0);
        g.data[0] = 0.9;
        g.data[1] = 0.3;
        let s = slice_of(&g, 0.5, 1.0);
        assert!((s.data[0] - 0.4).abs() < 1e-6 && s.data[1] == 0.0, "below the slice: nothing");
        let s = slice_of(&g, 0.0, 0.5);
        assert!((s.data[0] - 0.5).abs() < 1e-6 && (s.data[1] - 0.3).abs() < 1e-6, "cut at the top");
    }

    #[test]
    fn an_offset_is_what_a_ball_would_see() {
        // A flat square 0.5 high in the middle of a 10 x 10 grid.
        let mut g = Grid::new(10.0, 10.0, 40_000, 0.0);
        for iy in 0..g.ny {
            for ix in 0..g.nx {
                let (x, y) = (ix as f64 * g.cell, iy as f64 * g.cell);
                if (3.0..=7.0).contains(&x) && (3.0..=7.0).contains(&y) {
                    g.data[iy * g.nx + ix] = 0.5;
                }
            }
        }
        let up = offset_grid(&g, 0.4);
        assert!((up.sample(5.0, 5.0) - 0.9).abs() < 1e-3, "the top goes up by the distance: {}", up.sample(5.0, 5.0));
        // Beside the edge, as high as the ball's side: 0.5 + sqrt(0.4² - 0.3²).
        let side = 0.5 + (0.16f64 - 0.09).sqrt();
        assert!((up.sample(7.3, 5.0) as f64 - side).abs() < 0.03, "{}", up.sample(7.3, 5.0));
        assert_eq!(up.sample(7.6, 5.0), 0.0, "nothing past the distance");
        let down = offset_grid(&g, -0.2);
        assert!((down.sample(5.0, 5.0) - 0.3).abs() < 1e-3, "inward the top comes down: {}", down.sample(5.0, 5.0));
        assert_eq!(down.sample(7.5, 5.0), 0.0, "and nothing grows");
        assert!(down.sample(6.98, 5.0) < 0.3, "the edge drops away");
    }

    #[test]
    fn smoothing_softens_a_step_by_the_share_asked() {
        let mut g = Grid::new(10.0, 10.0, 10_000, 0.0);
        for iy in 0..g.ny {
            for ix in 0..g.nx {
                g.data[iy * g.nx + ix] = if (ix as f64 * g.cell) < 5.0 { 1.0 } else { 0.2 };
            }
        }
        let edge = (5.0 / g.cell) as usize;
        let row = g.ny / 2 * g.nx;
        let before = g.data[row + edge - 1];
        let half = smoothed(&g, 0.5, true);
        let full = smoothed(&g, 1.0, true);
        let next_to = half.data[row + edge - 1];
        assert!(next_to < before && next_to > full.data[row + edge - 1], "{before} {next_to}");
        assert_eq!(smoothed(&g, 0.0, true).data, g.data, "nothing at 0%");
        let mut holed = g.clone();
        holed.data[row + 2] = 0.0;
        assert_eq!(smoothed(&holed, 1.0, true).data[row + 2], 0.0, "empty stays empty");
    }

    #[test]
    fn a_grid_becomes_a_surface_and_an_outline() {
        let mut g = Grid::new(10.0, 10.0, 10_000, 0.0);
        for iy in 0..g.ny {
            for ix in 0..g.nx {
                let (x, y) = (ix as f64 * g.cell, iy as f64 * g.cell);
                if (2.0..6.0).contains(&x) && (3.0..7.0).contains(&y) {
                    g.data[iy * g.nx + ix] = 0.5;
                }
            }
        }
        let (map, top) = surface_from(&g).unwrap();
        assert!((top - 0.5).abs() < 1e-6);
        assert_eq!(map.value(4.0, 5.0), Some(1.0));
        assert_eq!(map.value(8.0, 8.0), None, "nothing outside");
        let outline = outline_of(&g);
        assert_eq!(outline.len(), 1);
        let (lo, hi) = crate::geom::bbox(outline.iter()).unwrap();
        assert!(
            (lo[0] - 2.0).abs() < 0.2 && (hi[0] - 6.0).abs() < 0.2 && (lo[1] - 3.0).abs() < 0.2 && (hi[1] - 7.0).abs() < 0.2,
            "{lo:?} {hi:?}"
        );
        assert!(surface_from(&Grid::new(10.0, 10.0, 100, 0.0)).is_none());
    }

    /// The section of a model: a bump in the middle of the line stands off it by its height.
    #[test]
    fn a_section_stands_the_heights_off_the_line() {
        let mut grid = Grid::new(100.0, 100.0, 10_000, 0.0);
        for y in 0..grid.ny {
            for x in 0..grid.nx {
                let (px, py) = (x as f64 * grid.cell, y as f64 * grid.cell);
                if (px - 50.0).hypot(py - 50.0) < 10.0 {
                    grid.data[y * grid.nx + x] = 5.0;
                }
            }
        }
        let path = section_path(&grid, [10.0, 50.0], [90.0, 50.0]).unwrap();
        let top = path.pts.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
        assert!((top - 55.0).abs() < 1e-6, "the bump 5 high above the line: {top}");
        assert!((path.pts[0][1] - 50.0).abs() < 1e-9 && (path.pts[path.pts.len() - 1][0] - 90.0).abs() < 1e-9);
    }
}
