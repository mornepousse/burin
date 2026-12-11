//! A model seen from straight above, and how its triangles become one.

use super::MOST_GRID_SIDE;
use crate::i18n::tr;
use crate::model3d::mesh::{self, ModelFile, Triangle};

/// A model seen from straight above: heights, and its size in the file's own units.
#[derive(Clone, Debug)]
pub(super) struct TopView {
    pub(super) w: usize,
    pub(super) h: usize,
    /// Rows from the low Y upward. 0 is nothing there; 1 to 65535 go from lowest to highest.
    pub(super) heights: Vec<u16>,
    pub(super) size: [f64; 3],
}

pub(super) fn top_view(tris: &[Triangle], max_side: usize) -> Result<TopView, String> {
    let finite = |t: &&Triangle| t.iter().flatten().all(|v| v.is_finite());
    let mut lo = [f32::MAX; 3];
    let mut hi = [f32::MIN; 3];
    for t in tris.iter().filter(finite) {
        for p in t {
            for a in 0..3 {
                lo[a] = lo[a].min(p[a]);
                hi[a] = hi[a].max(p[a]);
            }
        }
    }
    let size = [(hi[0] - lo[0]) as f64, (hi[1] - lo[1]) as f64, (hi[2] - lo[2]) as f64];
    if !(size[0] > 0.0 && size[1] > 0.0) {
        return Err(tr("This model has no width seen from above.").into());
    }
    let cell = size[0].max(size[1]) / max_side as f64;
    let w = ((size[0] / cell).ceil() as usize).max(1);
    let h = ((size[1] / cell).ceil() as usize).max(1);
    let mut top = vec![f32::NEG_INFINITY; w * h];
    let cell32 = cell as f32;
    for t in tris.iter().filter(finite) {
        // Pixel centres sit half a cell in.
        let sx = |p: &[f32; 3]| (p[0] - lo[0]) / cell32 - 0.5;
        let sy = |p: &[f32; 3]| (p[1] - lo[1]) / cell32 - 0.5;
        let (ax, ay, bx, by, cx, cy) = (sx(&t[0]), sy(&t[0]), sx(&t[1]), sy(&t[1]), sx(&t[2]), sy(&t[2]));
        let area = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax);
        if area.abs() < 1e-9 {
            continue; // Upright walls have no area from above.
        }
        let (x0, x1) = (ax.min(bx).min(cx).floor().max(0.0) as usize, (ax.max(bx).max(cx).ceil() as usize).min(w - 1));
        let (y0, y1) = (ay.min(by).min(cy).floor().max(0.0) as usize, (ay.max(by).max(cy).ceil() as usize).min(h - 1));
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (px, py) = (x as f32, y as f32);
                let w0 = ((bx - px) * (cy - py) - (by - py) * (cx - px)) / area;
                let w1 = ((cx - px) * (ay - py) - (cy - py) * (ax - px)) / area;
                let w2 = 1.0 - w0 - w1;
                // A touch of slack, so no pinholes open between neighbouring triangles.
                if w0 >= -1e-3 && w1 >= -1e-3 && w2 >= -1e-3 {
                    let z = w0 * t[0][2] + w1 * t[1][2] + w2 * t[2][2];
                    let cellz = &mut top[y * w + x];
                    *cellz = cellz.max(z);
                }
            }
        }
    }
    let range = (hi[2] - lo[2]).max(1e-9);
    let heights =
        top.iter().map(|z| if z.is_finite() { 1 + (((z - lo[2]) / range).clamp(0.0, 1.0) * 65534.0) as u16 } else { 0 }).collect();
    Ok(TopView { w, h, heights, size })
}

/// The heights of a model laid as `how` says.
pub(super) fn laid_view(tris: &[Triangle], pieces: &[Vec<usize>], how: &ModelFile) -> Result<TopView, String> {
    let own: Vec<Triangle> = match how.piece.and_then(|k| pieces.get(k)) {
        Some(p) => p.iter().map(|i| tris[*i]).collect(),
        None => tris.to_vec(),
    };
    top_view(&mesh::laid(&own, how.up, how.turn), MOST_GRID_SIDE)
}
