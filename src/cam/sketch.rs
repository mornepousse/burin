//! Sketch carving: a picture, or the 3D model seen from above, carved like a pencil drawing. Its
//! outlines become strokes that start and end fine, and its shadows hatching, crossed where they
//! are darkest. Burin's own: the strokes are found here from the picture's shades (crate::cam::photo).

use crate::cam::photo::{PhotoSource, Run, Shades};
use crate::geom::P;
use crate::model3d::relief::Grid;

/// The largest side of the picture the strokes are looked for in, in pixels.
const LARGEST_SIDE_PIXELS: usize = 700;

/// How dark the 3D model looks from above, lit from the top left: level parts are white, the sides
/// away from the light dark. Its outlines are found from the way its surface faces.
pub(super) fn shades_of_model(grid: &Grid) -> Shades {
    let scale = (LARGEST_SIDE_PIXELS as f64 / grid.nx.max(grid.ny) as f64).min(1.0);
    let (w, h) = (((grid.nx as f64 * scale) as usize).max(2), ((grid.ny as f64 * scale) as usize).max(2));
    let (dx, dy) = ((grid.nx - 1) as f64 * grid.cell / (w - 1) as f64, (grid.ny - 1) as f64 * grid.cell / (h - 1) as f64);
    // Rows from the top, as a picture's are.
    let height: Vec<f32> = (0..w * h).map(|i| grid.sample((i % w) as f64 * dx, (h - 1 - i / w) as f64 * dy)).collect();
    let height = blurred(&height, w, h, 1.0);
    let at = |x: usize, y: usize| height[y * w + x] as f64;
    let slopes: Vec<[f64; 2]> = (0..w * h)
        .map(|i| {
            let (x, y) = (i % w, i / w);
            let (x0, x1) = (x.saturating_sub(1), (x + 1).min(w - 1));
            let (y0, y1) = (y.saturating_sub(1), (y + 1).min(h - 1));
            [(at(x1, y) - at(x0, y)) / ((x1 - x0) as f64 * dx), (at(x, y0) - at(x, y1)) / ((y1 - y0) as f64 * dy)]
        })
        .collect();
    // A low relief has the same shadows as a high one: its usual slope counts as 45 degrees.
    let mut steep: Vec<f64> = slopes.iter().map(|s| s[0].hypot(s[1])).filter(|s| *s > 1e-4).collect();
    steep.sort_by(f64::total_cmp);
    let usual = steep.get(steep.len() * 3 / 4).copied().unwrap_or(1.0);
    let light = [-0.5, 0.5, std::f64::consts::FRAC_1_SQRT_2];
    let mut dark = Vec::with_capacity(w * h);
    let (mut east, mut north) = (Vec::with_capacity(w * h), Vec::with_capacity(w * h));
    for s in slopes {
        let n = [-s[0] / usual, -s[1] / usual, 1.0];
        let length = (n[0] * n[0] + n[1] * n[1] + 1.0).sqrt();
        let lit = (n[0] * light[0] + n[1] * light[1] + n[2] * light[2]) / length;
        dark.push(((light[2] - lit) / light[2]).clamp(0.0, 1.0) as f32);
        east.push((n[0] / length) as f32);
        north.push((n[1] / length) as f32);
    }
    Shades { w, h, dark, faces: vec![east, north] }
}

/// Where the 3D model sits as a picture to carve: the whole job.
pub(super) fn model_source(grid: &Grid) -> ([f64; 2], [f64; 2]) {
    ([0.0, 0.0], [(grid.nx - 1) as f64 * grid.cell, (grid.ny - 1) as f64 * grid.cell])
}

/// The strokes to carve, in order: the outlines, each from the end nearer the last, then the hatching.
pub(super) fn strokes(src: &PhotoSource, shades: &Shades, depth: f64, spacing: f64, angle: f64, inside: &dyn Fn(P) -> bool) -> Vec<Run> {
    let [w, h] = src.size;
    if w <= 0.0 || h <= 0.0 || depth <= 0.0 || spacing <= 0.0 {
        return Vec::new();
    }
    let small = reduced(shades);
    let lines = outlines(src, &small, depth, spacing);
    let mut out = in_order(kept_inside(lines, inside));
    if src.hatching {
        for (turn, darker_than) in [(0.0, 0.28), (65.0, 0.52), (-30.0, 0.76)] {
            out.extend(hatching(src, &small, depth, spacing, angle + turn, darker_than, inside));
        }
    }
    out.into_iter().map(|r| thinned(r, spacing * 0.05, depth * 0.02)).collect()
}

/// The distance between hatching lines when none is given: a groove, then as much wood.
pub fn spacing_for(depth: f64, tool_angle: f64) -> f64 {
    crate::cam::photo::spacing_for(depth, tool_angle) * 1.4
}

fn length(run: &Run) -> f64 {
    crate::geom::length_through(run.iter().map(|p| p.0))
}

/// Shades small enough to look for strokes in quickly.
fn reduced(s: &Shades) -> Shades {
    let scale = (LARGEST_SIDE_PIXELS as f64 / s.w.max(s.h) as f64).min(1.0);
    let (w, h) = (((s.w as f64 * scale) as usize).max(2), ((s.h as f64 * scale) as usize).max(2));
    let pick = |from: &[f32]| -> Vec<f32> {
        (0..w * h)
            .map(|i| {
                // The mean of the pixels it stands for.
                let (x0, y0) = ((i % w) * s.w / w, (i / w) * s.h / h);
                let (x1, y1) = (((i % w + 1) * s.w / w).max(x0 + 1), ((i / w + 1) * s.h / h).max(y0 + 1));
                let mut sum = 0.0;
                for y in y0..y1 {
                    sum += from[y * s.w + x0..y * s.w + x1].iter().sum::<f32>();
                }
                sum / ((x1 - x0) * (y1 - y0)) as f32
            })
            .collect()
    };
    Shades { w, h, dark: pick(&s.dark), faces: s.faces.iter().map(|f| pick(f)).collect() }
}

/// A picture made soft: each value becomes the mean of those around it, the nearer the weightier.
fn blurred(v: &[f32], w: usize, h: usize, sigma: f64) -> Vec<f32> {
    let reach = (sigma * 2.5).ceil() as isize;
    let weights: Vec<f32> = (-reach..=reach).map(|d| (-(d * d) as f64 / (2.0 * sigma * sigma)).exp() as f32).collect();
    let total: f32 = weights.iter().sum();
    let pass = |v: &[f32], step_x: isize, step_y: isize| -> Vec<f32> {
        (0..w * h)
            .map(|i| {
                let (x, y) = ((i % w) as isize, (i / w) as isize);
                let sum: f32 = (-reach..=reach)
                    .zip(&weights)
                    .map(|(d, k)| {
                        let (px, py) = ((x + d * step_x).clamp(0, w as isize - 1), (y + d * step_y).clamp(0, h as isize - 1));
                        v[py as usize * w + px as usize] * k
                    })
                    .sum();
                sum / total
            })
            .collect()
    };
    pass(&pass(v, 1, 0), 0, 1)
}

/// The picture's outlines as strokes: wherever its shade, or the way the model faces, changes
/// sharply. Each is as deep as its change is strong and comes up to nothing at its ends.
fn outlines(src: &PhotoSource, s: &Shades, depth: f64, spacing: f64) -> Vec<Run> {
    let (w, h) = (s.w, s.h);
    if w < 5 || h < 5 {
        return Vec::new();
    }
    let detail = src.detail.clamp(0.0, 1.0);
    let sigma = 3.0 - 2.0 * detail;
    // How the shades change around each pixel: the direction they change most in, and how much.
    let mut tensor = vec![[0.0f32; 3]; w * h];
    let channels: Vec<&Vec<f32>> = if s.faces.is_empty() { vec![&s.dark] } else { s.faces.iter().collect() };
    for channel in channels {
        let soft = blurred(channel, w, h, sigma);
        for y in 1..h - 1 {
            for x in 1..w - 1 {
                let at = |dx: isize, dy: isize| soft[(y as isize + dy) as usize * w + (x as isize + dx) as usize];
                let gx = (at(1, -1) + 2.0 * at(1, 0) + at(1, 1) - at(-1, -1) - 2.0 * at(-1, 0) - at(-1, 1)) / 8.0;
                let gy = (at(-1, 1) + 2.0 * at(0, 1) + at(1, 1) - at(-1, -1) - 2.0 * at(0, -1) - at(1, -1)) / 8.0;
                let t = &mut tensor[y * w + x];
                t[0] += gx * gx;
                t[1] += gx * gy;
                t[2] += gy * gy;
            }
        }
    }
    let change: Vec<([f32; 2], f32)> = tensor
        .iter()
        .map(|[a, b, c]| {
            let (mid, half) = ((a + c) / 2.0, (((a - c) / 2.0).powi(2) + b * b).sqrt());
            let turn = 0.5 * (2.0 * b).atan2(a - c);
            ([turn.cos(), turn.sin()], (mid + half).max(0.0).sqrt())
        })
        .collect();
    let mut strengths: Vec<f32> = change.iter().map(|c| c.1).filter(|m| *m > 1e-4).collect();
    if strengths.is_empty() {
        return Vec::new();
    }
    strengths.sort_by(f32::total_cmp);
    let strong = strengths[(strengths.len() * 97 / 100).min(strengths.len() - 1)];
    let high = (strong * (0.75 - 0.6 * detail as f32)).max(0.004);
    let low = high * 0.4;
    // Only the crest of each change is the line.
    let between = |x: f32, y: f32| -> f32 {
        let (x0, y0) = (x.floor().clamp(0.0, (w - 2) as f32), y.floor().clamp(0.0, (h - 2) as f32));
        let (fx, fy) = (x - x0, y - y0);
        let m = |dx: usize, dy: usize| change[(y0 as usize + dy) * w + x0 as usize + dx].1;
        (m(0, 0) * (1.0 - fx) + m(1, 0) * fx) * (1.0 - fy) + (m(0, 1) * (1.0 - fx) + m(1, 1) * fx) * fy
    };
    let mut crest = vec![false; w * h];
    for y in 2..h - 2 {
        for x in 2..w - 2 {
            let ([dx, dy], m) = change[y * w + x];
            let (fx, fy) = (x as f32, y as f32);
            crest[y * w + x] = m > low && m >= between(fx + dx, fy + dy) && m > between(fx - dx, fy - dy);
        }
    }
    let mut lines: Vec<(Vec<usize>, f32)> = chains(&crest, w, h)
        .into_iter()
        .map(|c| {
            let peak = c.iter().map(|i| change[*i].1).fold(0.0, f32::max);
            (c, peak)
        })
        .filter(|(_, peak)| *peak > high)
        .collect();
    // The strongest first: a fainter line running right along one already drawn is left out.
    lines.sort_by(|a, b| b.1.total_cmp(&a.1).then(b.0.len().cmp(&a.0.len())));
    let pixel = (src.size[0] / w as f64).min(src.size[1] / h as f64);
    let gap = ((spacing * 0.8 / pixel).round() as isize).clamp(1, 12);
    let shortest = (spacing * 2.5 / pixel).max(6.0) as usize;
    let mut drawn = vec![false; w * h];
    let mut out = Vec::new();
    for (chain, _) in lines {
        let mut part: Vec<usize> = Vec::new();
        let mut parts = Vec::new();
        for i in chain {
            if drawn[i] {
                parts.push(std::mem::take(&mut part));
            } else {
                part.push(i);
            }
        }
        parts.push(part);
        for part in parts.into_iter().filter(|p| p.len() >= shortest) {
            for &i in &part {
                let (x, y) = ((i % w) as isize, (i / w) as isize);
                for py in (y - gap).max(0)..=(y + gap).min(h as isize - 1) {
                    for px in (x - gap).max(0)..=(x + gap).min(w as isize - 1) {
                        drawn[py as usize * w + px as usize] = true;
                    }
                }
            }
            let points: Vec<([f64; 2], f64)> = part
                .iter()
                .map(|&i| {
                    let weight = 0.45 + 0.55 * (change[i].1 / strong).min(1.0) as f64;
                    let (u, v) = (((i % w) as f64 + 0.5) / w as f64, 1.0 - ((i / w) as f64 + 0.5) / h as f64);
                    ([src.at[0] + u * src.size[0], src.at[1] + v * src.size[1]], weight * depth)
                })
                .collect();
            out.push(tapered(smoothed(points), spacing * 2.0));
        }
    }
    out
}

/// Lines of neighbouring pixels, each pixel in one line.
fn chains(on: &[bool], w: usize, h: usize) -> Vec<Vec<usize>> {
    let mut left = on.to_vec();
    let near = |i: usize, left: &[bool]| -> Vec<usize> {
        let (x, y) = ((i % w) as isize, (i / w) as isize);
        // Straight neighbours before slanted ones, so a line takes no corner it needn't.
        [(1, 0), (0, 1), (-1, 0), (0, -1), (1, 1), (-1, 1), (-1, -1), (1, -1)]
            .iter()
            .filter_map(|(dx, dy)| {
                let (px, py) = (x + dx, y + dy);
                let inside = px >= 0 && py >= 0 && px < w as isize && py < h as isize;
                inside.then(|| py as usize * w + px as usize).filter(|j| left[*j])
            })
            .collect()
    };
    let mut out = Vec::new();
    for start in 0..on.len() {
        if !left[start] {
            continue;
        }
        left[start] = false;
        let mut line = std::collections::VecDeque::from([start]);
        for forward in [true, false] {
            let mut end = start;
            while let Some(&next) = near(end, &left).first() {
                left[next] = false;
                // Its other neighbours at the same spot belong to the line already.
                if forward {
                    line.push_back(next);
                } else {
                    line.push_front(next);
                }
                end = next;
            }
        }
        out.push(line.into());
    }
    out
}

/// The steps from pixel to pixel taken out of a line.
fn smoothed(mut points: Run) -> Run {
    for _ in 0..4 {
        let old = points.clone();
        for i in 1..old.len().saturating_sub(1) {
            let mean = |a: f64, b: f64, c: f64| (a + 2.0 * b + c) / 4.0;
            let (a, b, c) = (old[i - 1], old[i], old[i + 1]);
            points[i] = ([mean(a.0[0], b.0[0], c.0[0]), mean(a.0[1], b.0[1], c.0[1])], mean(a.1, b.1, c.1));
        }
    }
    points
}

/// A stroke that comes up to nearly nothing over `over` at each end, as a pencil's does.
fn tapered(mut run: Run, over: f64) -> Run {
    let total = length(&run);
    let over = over.min(total * 0.4).max(crate::geom::SAME);
    let mut gone = 0.0;
    for i in 0..run.len() {
        if i > 0 {
            gone += (run[i].0[0] - run[i - 1].0[0]).hypot(run[i].0[1] - run[i - 1].0[1]);
        }
        let from_end = gone.min(total - gone).max(0.0);
        run[i].1 *= (0.15 + 0.85 * from_end / over).min(1.0);
    }
    run
}

/// Leaves out points the straight line between their neighbours passes within `near` of, its depth
/// within `deep` of theirs.
fn thinned(run: Run, near: f64, deep: f64) -> Run {
    if run.len() < 3 {
        return run;
    }
    let mut kept = vec![run[0]];
    let mut from = 0;
    for i in 1..run.len() - 1 {
        let (p, q) = (run[from], run[i + 1]);
        let d = [q.0[0] - p.0[0], q.0[1] - p.0[1]];
        let square = (d[0] * d[0] + d[1] * d[1]).max(1e-24);
        // No more points are tried at once than a long curve needs.
        let fits = i - from < 200
            && run[from + 1..=i].iter().all(|r| {
                let v = [r.0[0] - p.0[0], r.0[1] - p.0[1]];
                let t = ((v[0] * d[0] + v[1] * d[1]) / square).clamp(0.0, 1.0);
                (v[0] - d[0] * t).hypot(v[1] - d[1] * t) <= near && (p.1 + (q.1 - p.1) * t - r.1).abs() <= deep
            });
        if !fits {
            kept.push(run[i]);
            from = i;
        }
    }
    kept.push(run[run.len() - 1]);
    kept
}

/// The parts of strokes within the chosen shapes.
fn kept_inside(runs: Vec<Run>, inside: &dyn Fn(P) -> bool) -> Vec<Run> {
    let mut out = Vec::new();
    for run in runs {
        for part in run.split(|(p, _)| !inside(*p)) {
            if part.len() > 1 {
                out.push(part.to_vec());
            }
        }
    }
    out
}

/// The strokes ordered so that each starts near where the last ended, turned round when that's nearer.
fn in_order(mut runs: Vec<Run>) -> Vec<Run> {
    let mut out = Vec::with_capacity(runs.len());
    let mut at = [0.0, 0.0];
    let far = |p: P, at: P| (p[0] - at[0]).hypot(p[1] - at[1]);
    while !runs.is_empty() {
        let mut best = (0, false, f64::MAX);
        for (k, r) in runs.iter().enumerate() {
            let (start, end) = (far(r[0].0, at), far(r[r.len() - 1].0, at));
            if start.min(end) < best.2 {
                best = (k, end < start, start.min(end));
            }
        }
        let mut run = runs.swap_remove(best.0);
        if best.1 {
            run.reverse();
        }
        at = run[run.len() - 1].0;
        out.push(run);
    }
    out
}

/// Hatching lines at `angle` over everything darker than `darker_than`, a little uneven as a hand
/// draws them, and always the same way for the same picture.
fn hatching(src: &PhotoSource, s: &Shades, depth: f64, spacing: f64, angle: f64, darker_than: f64, inside: &dyn Fn(P) -> bool) -> Vec<Run> {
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
    let mut seed = 0x9E37_79B9u64 ^ (angle.to_bits() >> 20);
    let mut uneven = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % 2001) as f64 / 1000.0 - 1.0
    };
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
        let mut row: Vec<Run> = points
            .split(|p| p.is_none())
            .map(|r| r.iter().flatten().copied().collect::<Run>())
            .filter(|r| length(r) > spacing * 1.5)
            .map(|r| tapered(r, spacing * 1.5))
            .collect();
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

#[cfg(test)]
mod tests {
    use super::*;

    fn source(hatching: bool) -> PhotoSource {
        PhotoSource { at: [1.0, 2.0], size: [10.0, 10.0], sketch: true, hatching, ..PhotoSource::default() }
    }

    /// A black disc on white, its middle in the picture's, three tenths of its width across its half.
    fn disc() -> Shades {
        let n = 200;
        let dark = (0..n * n)
            .map(|i| {
                let (x, y) = ((i % n) as f64 - 99.5, (i / n) as f64 - 99.5);
                if x.hypot(y) < 60.0 {
                    1.0
                } else {
                    0.0
                }
            })
            .collect();
        Shades { w: n, h: n, dark, faces: Vec::new() }
    }

    #[test]
    fn a_discs_outline_is_drawn_all_round() {
        let runs = strokes(&source(false), &disc(), 0.1, 0.2, 45.0, &|_| true);
        let total: f64 = runs.iter().map(length).sum();
        let round = std::f64::consts::TAU * 3.0;
        assert!(total > round * 0.85 && total < round * 1.15, "{total} for {round}");
        for (p, d) in runs.iter().flatten() {
            let r = (p[0] - 6.0).hypot(p[1] - 7.0);
            assert!((r - 3.0).abs() < 0.15, "on the edge: {r}");
            assert!(*d > 0.0 && *d <= 0.1 + crate::geom::SAME);
        }
        // Each stroke starts and ends fine.
        for r in &runs {
            assert!(r[0].1 < 0.03 && r[r.len() - 1].1 < 0.03, "{:?}", r[0]);
        }
    }

    #[test]
    fn the_dark_is_hatched_and_the_light_left_alone() {
        let runs = strokes(&source(true), &disc(), 0.1, 0.2, 45.0, &|_| true);
        let outline = strokes(&source(false), &disc(), 0.1, 0.2, 45.0, &|_| true);
        assert!(runs.len() > outline.len() + 50);
        for (p, _) in runs.iter().flatten() {
            assert!((p[0] - 6.0).hypot(p[1] - 7.0) < 3.2, "{p:?}");
        }
        let mut light = source(true);
        light.light_deep = true;
        let runs = strokes(&light, &disc(), 0.1, 0.2, 45.0, &|_| true);
        assert!(runs.iter().flatten().any(|(p, _)| (p[0] - 6.0).hypot(p[1] - 7.0) > 4.0));
    }

    #[test]
    fn chosen_shapes_keep_the_strokes_inside() {
        let runs = strokes(&source(true), &disc(), 0.1, 0.2, 45.0, &|p| p[0] < 6.0);
        assert!(!runs.is_empty());
        assert!(runs.iter().flatten().all(|(p, _)| p[0] < 6.0));
    }

    #[test]
    fn the_same_picture_gives_the_same_strokes() {
        let go = || strokes(&source(true), &disc(), 0.1, 0.2, 45.0, &|_| true);
        assert_eq!(go(), go());
    }

    #[test]
    fn a_dome_is_outlined_and_shaded_away_from_the_light() {
        let mut g = Grid::new(10.0, 10.0, 40_000, 0.0);
        for i in 0..g.data.len() {
            let (x, y) = ((i % g.nx) as f64 * g.cell - 5.0, (i / g.nx) as f64 * g.cell - 5.0);
            g.data[i] = (9.0 - x * x - y * y).max(0.0).sqrt() as f32 * 0.1;
        }
        let shades = shades_of_model(&g);
        // Toward the bottom right it is dark, toward the top left lit, and the ground is white.
        assert!(shades.at(0.65, 0.35) > 0.4, "{}", shades.at(0.65, 0.35));
        assert!(shades.at(0.35, 0.65) < 0.05 && shades.at(0.05, 0.05) < 0.05);
        let (at, size) = model_source(&g);
        let src = PhotoSource { at, size, ..source(true) };
        let runs = strokes(&src, &shades, 0.1, 0.2, 45.0, &|_| true);
        let on_rim = runs.iter().flatten().filter(|(p, _)| ((p[0] - 5.0).hypot(p[1] - 5.0) - 3.0).abs() < 0.25).count();
        assert!(on_rim > 20, "{on_rim}");
        assert!(runs.iter().flatten().all(|(p, _)| (p[0] - 5.0).hypot(p[1] - 5.0) < 3.4));
    }

    #[test]
    fn nothing_to_draw_gives_no_strokes() {
        let white = Shades { w: 50, h: 50, dark: vec![0.0; 2500], faces: Vec::new() };
        assert!(strokes(&source(true), &white, 0.1, 0.2, 45.0, &|_| true).is_empty());
        let tiny = Shades { w: 1, h: 1, dark: vec![1.0], faces: Vec::new() };
        let _ = strokes(&source(true), &tiny, 0.1, 0.2, 45.0, &|_| true);
    }
}
