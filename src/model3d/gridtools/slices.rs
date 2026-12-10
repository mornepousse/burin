//! A model cut into slices, one per board.

use crate::model3d::relief::Grid;

/// What's left over must be more than this for one more slice.
const SLICE_LEFT_OVER: f64 = 1e-5;

/// A model isn't cut in more slices than this.
pub const MOST_SLICES: usize = 200;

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
