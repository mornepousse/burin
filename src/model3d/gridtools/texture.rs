//! A tile repeated over an area as a texture.

use crate::geometry::geom::P;
use crate::model3d::relief::Grid;

/// The texture's settings are percentages of the tile (100), and all start at 0. The least
/// spacing, in percent: the tiles then overlap.
pub const TEXTURE_SPACING_LEAST: f64 = -99.9;
/// The most spacing, and the most shift of every other row or column (from 0), in percent.
pub const TEXTURE_MOST: f64 = 100.0;
/// Burin's own limit: how many overlapping tiles one place looks at each way, so a spacing near
/// -99.9% (a thousand tiles over each other) stays quick.
const TEXTURE_MOST_OVERLAP: i64 = 16;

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
