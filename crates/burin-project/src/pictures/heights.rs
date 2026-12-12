//! Heights taken from a picture, turned over and softened, for a 3D shape made from it.

use super::Image;

/// A picture as heights: rows from the bottom, light is high.
pub fn picture_heights(img: &Image, max_side: usize) -> (usize, usize, Vec<u16>) {
    let stride = img.w.max(img.h).div_ceil(max_side).max(1);
    let (w, h) = ((img.w / stride).max(1), (img.h / stride).max(1));
    let mut out = Vec::with_capacity(w * h);
    for y in (0..h).rev() {
        for x in 0..w {
            let c = img.pixel(x * stride, y * stride);
            let light = (0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]) / 255.0;
            out.push(1 + (light.clamp(0.0, 1.0) * 65534.0) as u16);
        }
    }
    (w, h, out)
}

/// Dark becomes high and high becomes low; empty cells stay empty.
pub fn inverted_heights(heights: &[u16]) -> Vec<u16> {
    heights.iter().map(|v| if *v == 0 { 0 } else { 65536 - *v as u32 } as u16).collect()
}

/// Softens a height grid, `passes` times over; empty cells stay empty.
pub fn smoothed_heights(heights: &[u16], w: usize, h: usize, passes: usize) -> Vec<u16> {
    let mut now = heights.to_vec();
    for _ in 0..passes {
        let before = now.clone();
        for y in 0..h {
            for x in 0..w {
                if before[y * w + x] == 0 {
                    continue;
                }
                let (mut sum, mut count) = (0u32, 0u32);
                for ny in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                    for nx in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                        let v = before[ny * w + nx];
                        if v != 0 {
                            sum += v as u32;
                            count += 1;
                        }
                    }
                }
                now[y * w + x] = (sum / count) as u16;
            }
        }
    }
    now
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn a_picture_keeps_top_at_the_top_and_light_high() {
        // Two rows: white on top, black underneath.
        let img = Image { w: 1, h: 2, rgba: Arc::new(vec![255, 255, 255, 255, 0, 0, 0, 255]) };
        let (w, h, heights) = picture_heights(&img, 100);
        assert_eq!((w, h), (1, 2));
        assert!(heights[0] < 10, "row 0 of the result is the bottom of the picture");
        assert!(heights[1] > 65000);
        let flipped = inverted_heights(&heights);
        assert!(flipped[0] > 65000 && flipped[1] < 10);
    }

    #[test]
    fn large_pictures_are_reduced() {
        let img = Image { w: 3000, h: 1500, rgba: Arc::new(vec![128; 3000 * 1500 * 4]) };
        let (w, h, heights) = picture_heights(&img, 800);
        assert!(w <= 800 && h <= 800 && heights.len() == w * h, "{w} {h}");
    }

    #[test]
    fn smoothing_softens_steps_and_leaves_empty_cells_alone() {
        let heights = vec![1000, 1000, 0, 3000, 3000, 0];
        let soft = smoothed_heights(&heights, 3, 2, 1);
        assert!(soft[0] > 1000 && soft[0] < 3000, "{soft:?}");
        assert_eq!(soft[2], 0);
        assert_eq!(smoothed_heights(&heights, 3, 2, 0), heights);
    }
}
