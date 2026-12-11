//! The hatching over the dark parts of a picture.

use super::blurred;
use super::runs::{length, tapered};
use crate::cam::photo::{PhotoSource, Run, Shades};
use crate::geometry::geom::P;

/// Hatching lines at `angle` over everything darker than `darker_than`, a little uneven as a hand
/// draws them, and always the same way for the same picture.
pub(super) fn hatching(
    src: &PhotoSource,
    s: &Shades,
    depth: f64,
    spacing: f64,
    angle: f64,
    darker_than: f64,
    inside: &dyn Fn(P) -> bool,
) -> Vec<Run> {
    let [w, h] = src.size;
    let soft = Shades { w: s.w, h: s.h, dark: blurred(&s.dark, s.w, s.h, 1.5), faces: Vec::new() };
    let (sin, cos) = angle.to_radians().sin_cos();
    let (along, across) = ([cos, sin], [-sin, cos]);
    let span = |d: [f64; 2]| {
        let dots = [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]].map(|q| q[0] * d[0] + q[1] * d[1]);
        (dots.iter().copied().fold(f64::MAX, f64::min), dots.iter().copied().fold(f64::MIN, f64::max))
    };
    let ((a0, a1), (b0, b1)) = (span(along), span(across));
    let step = (spacing / 4.0).max((a1 - a0) / 3000.0);
    let mut uneven = uneven_for(angle);
    let mut out = Vec::new();
    let mut back = false;
    for k in 0..((b1 - b0) / spacing).floor() as usize {
        let b = b0 + spacing * (k as f64 + 0.5 + 0.12 * uneven());
        let threshold = darker_than + 0.04 * uneven();
        let points: Vec<Option<(P, f64)>> = (0..=((a1 - a0) / step) as usize)
            .map(|i| {
                let a = a0 + step * i as f64;
                let q = [a * along[0] + b * across[0], a * along[1] + b * across[1]];
                let on_job = [src.at[0] + q[0], src.at[1] + q[1]];
                if !(0.0..=w).contains(&q[0]) || !(0.0..=h).contains(&q[1]) || !inside(on_job) {
                    return None;
                }
                let dark = soft.at(q[0] / w, q[1] / h);
                let t = if src.light_deep { 1.0 - dark } else { dark };
                let t = t.clamp(0.0, 1.0).powf(src.contrast.max(0.05));
                (t > threshold).then(|| (on_job, depth * (0.3 + 0.4 * (t - threshold)).min(0.6)))
            })
            .collect();
        let mut row = strokes_of_line(&points, spacing);
        if back {
            row.reverse();
            row.iter_mut().for_each(|r| r.reverse());
        }
        if !row.is_empty() {
            back = !back;
        }
        out.extend(row);
    }
    out
}

/// Numbers from -1 to 1 that follow no order the eye can see, and always the same ones for the same angle.
fn uneven_for(angle: f64) -> impl FnMut() -> f64 {
    let mut seed = 0x9E37_79B9u64 ^ (angle.to_bits() >> 20);
    move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % 2001) as f64 / 1000.0 - 1.0
    }
}

/// The strokes of one hatching line: its stretches over the dark that are long enough to show, each with fine ends.
fn strokes_of_line(points: &[Option<(P, f64)>], spacing: f64) -> Vec<Run> {
    points
        .split(|p| p.is_none())
        .map(|r| r.iter().flatten().copied().collect::<Run>())
        .filter(|r| length(r) > spacing * 1.5)
        .map(|r| tapered(r, spacing * 1.5))
        .collect()
}
