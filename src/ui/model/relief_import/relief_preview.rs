//! Heights shown as a small picture, for the form that makes a 3D shape from a picture.

use egui::Color32;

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
            out.pixels_mut()[y * pw + x] = Color32::from_rgb((235.0 * light) as u8, (205.0 * light) as u8, (165.0 * light) as u8);
        }
    }
    out
}
