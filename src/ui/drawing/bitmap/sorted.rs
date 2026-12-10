//! A picture sorted into a few colours, ready to trace.

use super::Image;
use std::sync::Arc;

/// The picture sorted into a few colours, ready to trace.
#[derive(Clone, Debug)]
pub(crate) struct Sorted {
    pub(super) w: usize,
    pub(super) h: usize,
    /// Which colour each cell belongs to, rows from the top.
    pub(super) labels: Arc<Vec<u8>>,
    pub(super) palette: Vec<[u8; 3]>,
}

/// Black and white: everything darker than `threshold` (0 to 1) is one colour.
pub(super) fn sort_black_white(img: &Image, threshold: f32) -> Sorted {
    let (stride, w, h) = work_size(img);
    let mut labels = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            labels.push(u8::from(lightness(img.pixel(x * stride, y * stride)) >= threshold * 255.0));
        }
    }
    Sorted { w, h, labels: Arc::new(labels), palette: vec![[0, 0, 0], [255, 255, 255]] }
}

/// Sorts the picture into up to `count` colours by repeated averaging.
pub(crate) fn sort_colors(img: &Image, count: usize) -> Sorted {
    let count = count.clamp(2, 16);
    let (stride, w, h) = work_size(img);
    let sample_step = ((w * h) / 20_000).max(1);
    let mut samples: Vec<[f32; 3]> = Vec::new();
    for i in (0..w * h).step_by(sample_step) {
        samples.push(img.pixel((i % w) * stride, (i / w) * stride));
    }
    // Start from the darkest colour, then keep adding whichever colour is least like
    // those chosen: a small patch still gets its own colour when one colour fills most of the picture.
    let far = |a: &[f32; 3], b: &[f32; 3]| (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2);
    let darkest = samples.iter().copied().min_by(|a, b| lightness(*a).total_cmp(&lightness(*b))).unwrap_or([0.0; 3]);
    let mut centres = vec![darkest];
    while centres.len() < count {
        let gap = |s: &[f32; 3]| centres.iter().map(|c| far(s, c)).fold(f32::MAX, f32::min);
        let next = samples.iter().copied().max_by(|a, b| gap(a).total_cmp(&gap(b))).unwrap_or(darkest);
        centres.push(next);
    }
    let nearest = |c: [f32; 3], centres: &[[f32; 3]]| -> usize {
        let gap = |p: &[f32; 3]| (p[0] - c[0]).powi(2) + (p[1] - c[1]).powi(2) + (p[2] - c[2]).powi(2);
        (0..centres.len()).min_by(|a, b| gap(&centres[*a]).total_cmp(&gap(&centres[*b]))).unwrap_or(0)
    };
    for _ in 0..10 {
        let mut sums = vec![[0f32; 4]; count];
        for s in &samples {
            let k = nearest(*s, &centres);
            sums[k][0] += s[0];
            sums[k][1] += s[1];
            sums[k][2] += s[2];
            sums[k][3] += 1.0;
        }
        for (centre, sum) in centres.iter_mut().zip(&sums) {
            if sum[3] > 0.0 {
                *centre = [sum[0] / sum[3], sum[1] / sum[3], sum[2] / sum[3]];
            }
        }
    }
    // Colours that ended up the same count as one.
    let mut unique: Vec<[f32; 3]> = Vec::new();
    for c in centres {
        if !unique.iter().any(|u| (u[0] - c[0]).abs() + (u[1] - c[1]).abs() + (u[2] - c[2]).abs() < 12.0) {
            unique.push(c);
        }
    }
    unique.sort_by(|a, b| lightness(*a).total_cmp(&lightness(*b)));
    let mut labels = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            labels.push(nearest(img.pixel(x * stride, y * stride), &unique) as u8);
        }
    }
    let palette = unique.iter().map(|c| [c[0] as u8, c[1] as u8, c[2] as u8]).collect();
    Sorted { w, h, labels: Arc::new(labels), palette }
}

/// How light a colour is, from 0 (black) to 255 (white).
fn lightness(c: [f32; 3]) -> f32 {
    0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]
}

/// Reduces a large picture for tracing: one in every `stride` pixels.
fn work_size(img: &Image) -> (usize, usize, usize) {
    let stride = img.w.max(img.h).div_ceil(1000).max(1);
    (stride, (img.w / stride).max(1), (img.h / stride).max(1))
}
