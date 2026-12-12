//! A model seen from straight above, and how its triangles become one.

use crate::mesh::{self, ModelFile, Triangle};
use burin_base::i18n::tr;

/// A model seen from straight above: heights, and its size in the file's own units.
#[derive(Clone, Debug)]
pub struct TopView {
    pub w: usize,
    pub h: usize,
    /// Rows from the low Y upward. 0 is nothing there; 1 to 65535 go from lowest to highest.
    pub heights: Vec<u16>,
    pub size: [f64; 3],
}

pub fn top_view(tris: &[Triangle], max_side: usize) -> Result<TopView, String> {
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

/// The heights of a model laid as `how` says, on a grid at most `max_side` cells across.
pub fn laid_view(tris: &[Triangle], pieces: &[Vec<usize>], how: &ModelFile, max_side: usize) -> Result<TopView, String> {
    let own: Vec<Triangle> = match how.piece.and_then(|k| pieces.get(k)) {
        Some(p) => p.iter().map(|i| tris[*i]).collect(),
        None => tris.to_vec(),
    };
    top_view(&mesh::laid(&own, how.up, how.turn), max_side)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A square pyramid: base 10 by 10 at z = 0, top at z = 5.
    fn pyramid() -> Vec<Triangle> {
        let (a, b, c, d) = ([0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0], [0.0, 10.0, 0.0]);
        let tip = [5.0, 5.0, 5.0];
        vec![[a, b, tip], [b, c, tip], [c, d, tip], [d, a, tip], [a, c, b], [a, d, c]]
    }

    #[test]
    fn a_pyramid_seen_from_above_peaks_in_the_middle() {
        let v = top_view(&pyramid(), 100).unwrap();
        assert_eq!((v.w, v.h), (100, 100));
        assert_eq!(v.size, [10.0, 10.0, 5.0]);
        let at = |x: usize, y: usize| v.heights[y * v.w + x] as f64 / 65535.0;
        assert!(at(50, 50) > 0.97, "{}", at(50, 50));
        assert!(at(25, 50) > 0.45 && at(25, 50) < 0.55, "halfway up: {}", at(25, 50));
        assert!(at(1, 1) < 0.06, "{}", at(1, 1));
        assert!(v.heights.iter().all(|h| *h > 0), "no pinholes between the triangles");
    }

    #[test]
    fn parts_the_model_does_not_cover_stay_empty() {
        // One triangle covers only half of its box.
        let v = top_view(&[[[0.0, 0.0, 0.0], [10.0, 0.0, 1.0], [0.0, 10.0, 2.0]]], 50).unwrap();
        assert_eq!(v.heights[v.w * v.h - 1], 0);
        assert!(v.heights[0] > 0);
    }

    #[test]
    fn a_model_with_no_width_is_explained() {
        let wall = [[[0.0, 0.0, 0.0], [0.0, 10.0, 0.0], [0.0, 0.0, 5.0]]];
        assert!(top_view(&wall, 50).unwrap_err().contains("no width"));
    }

    #[test]
    fn broken_numbers_in_a_model_do_not_spoil_it() {
        let mut tris = pyramid();
        tris.push([[f32::NAN, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
        assert_eq!(top_view(&tris, 20).unwrap().size, [10.0, 10.0, 5.0]);
    }
}
