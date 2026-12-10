//! Heights taken from a picture, turned over, softened, and shown as a picture again.

use crate::ui::drawing::bitmap::Image;
use egui::Color32;

/// A picture as heights: rows from the bottom, light is high.
pub(super) fn picture_heights(img: &Image, max_side: usize) -> (usize, usize, Vec<u16>) {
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
pub(super) fn inverted(heights: &[u16]) -> Vec<u16> {
    heights.iter().map(|v| if *v == 0 { 0 } else { 65536 - *v as u32 } as u16).collect()
}

/// Softens a height grid, `passes` times over; empty cells stay empty.
pub(super) fn smoothed(heights: &[u16], w: usize, h: usize, passes: usize) -> Vec<u16> {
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

/// Heights as a small picture, lit from the top left; nothing is see-through.
pub(super) fn relief_picture(w: usize, h: usize, heights: &[u16], side: usize) -> egui::ColorImage {
    let k = (w.max(h) as f64 / side as f64).max(1.0);
    let (pw, ph) = (((w as f64 / k) as usize).max(1), ((h as f64 / k) as usize).max(1));
    let at = |x: isize, y: isize| {
        let (x, y) = (x.clamp(0, pw as isize - 1) as f64, y.clamp(0, ph as isize - 1) as f64);
        heights[((h - 1) - ((y * k) as usize).min(h - 1)) * w + ((x * k) as usize).min(w - 1)]
    };
    let mut out = egui::ColorImage::filled([pw, ph], Color32::TRANSPARENT);
    for y in 0..ph {
        for x in 0..pw {
            let (px, py) = (x as isize, y as isize);
            let v = at(px, py);
            if v == 0 {
                continue;
            }
            let high = v as f32 / 65535.0;
            let slope = (at(px - 1, py) as f32 - at(px + 1, py) as f32 + at(px, py - 1) as f32 - at(px, py + 1) as f32) / 65535.0;
            let light = (0.25 + 0.5 * high - slope * 1.5).clamp(0.05, 1.0);
            out.pixels[y * pw + x] = Color32::from_rgb((235.0 * light) as u8, (205.0 * light) as u8, (165.0 * light) as u8);
        }
    }
    out
}
