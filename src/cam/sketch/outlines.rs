//! The outlines of a picture as strokes: where its shade changes sharply.

use super::blurred;
use super::runs::tapered;
use crate::cam::photo::{PhotoSource, Run, Shades};

/// How the shades change around each pixel of a picture `w` by `h`: the direction they change
/// most in, and how much.
struct Change {
    w: usize,
    h: usize,
    at: Vec<([f32; 2], f32)>,
}

impl Change {
    /// From the picture's shade, or from the way the model faces, made soft by `sigma` first.
    fn of(s: &Shades, sigma: f64) -> Change {
        let (w, h) = (s.w, s.h);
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
        let at = tensor
            .iter()
            .map(|[a, b, c]| {
                let (mid, half) = ((a + c) / 2.0, (((a - c) / 2.0).powi(2) + b * b).sqrt());
                let turn = 0.5 * (2.0 * b).atan2(a - c);
                ([turn.cos(), turn.sin()], (mid + half).max(0.0).sqrt())
            })
            .collect();
        Change { w, h, at }
    }

    /// The pixels on the crest of a change stronger than `low`: only the crest is the line.
    fn crests(&self, low: f32) -> Vec<bool> {
        let (w, h, change) = (self.w, self.h, &self.at);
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
        crest
    }

    /// The lines along the crests, each with its strongest change, those that reach `high` only:
    /// the strongest first, and of two as strong the longer.
    fn lines(&self, low: f32, high: f32) -> Vec<(Vec<usize>, f32)> {
        let mut lines: Vec<(Vec<usize>, f32)> = chains(&self.crests(low), self.w, self.h)
            .into_iter()
            .map(|c| {
                let peak = c.iter().map(|i| self.at[*i].1).fold(0.0, f32::max);
                (c, peak)
            })
            .filter(|(_, peak)| *peak > high)
            .collect();
        lines.sort_by(|a, b| b.1.total_cmp(&a.1).then(b.0.len().cmp(&a.0.len())));
        lines
    }
}

/// The picture's outlines as strokes: wherever its shade, or the way the model faces, changes
/// sharply. Each is as deep as its change is strong and comes up to nothing at its ends.
pub(super) fn outlines(src: &PhotoSource, s: &Shades, depth: f64, spacing: f64) -> Vec<Run> {
    let (w, h) = (s.w, s.h);
    if w < 5 || h < 5 {
        return Vec::new();
    }
    let detail = src.detail.clamp(0.0, 1.0);
    let sigma = 3.0 - 2.0 * detail;
    let change = Change::of(s, sigma);
    let mut strengths: Vec<f32> = change.at.iter().map(|c| c.1).filter(|m| *m > 1e-4).collect();
    if strengths.is_empty() {
        return Vec::new();
    }
    strengths.sort_by(f32::total_cmp);
    let strong = strengths[(strengths.len() * 97 / 100).min(strengths.len() - 1)];
    let high = (strong * (0.75 - 0.6 * detail as f32)).max(0.004);
    let low = high * 0.4;
    // The strongest first: a fainter line running right along one already drawn is left out.
    let lines = change.lines(low, high);
    let pixel = (src.size[0] / w as f64).min(src.size[1] / h as f64);
    let gap = ((spacing * 0.8 / pixel).round() as isize).clamp(1, 12);
    let shortest = (spacing * 2.5 / pixel).max(6.0) as usize;
    let mut drawn = vec![false; w * h];
    let mut out = Vec::new();
    for (chain, _) in lines {
        for part in not_yet_drawn(chain, &drawn).into_iter().filter(|p| p.len() >= shortest) {
            mark_drawn(&mut drawn, &part, (w, h), gap);
            let points: Vec<([f64; 2], f64)> = part
                .iter()
                .map(|&i| {
                    let weight = 0.45 + 0.55 * (change.at[i].1 / strong).min(1.0) as f64;
                    let (u, v) = (((i % w) as f64 + 0.5) / w as f64, 1.0 - ((i / w) as f64 + 0.5) / h as f64);
                    ([src.at[0] + u * src.size[0], src.at[1] + v * src.size[1]], weight * depth)
                })
                .collect();
            out.push(tapered(smoothed(points), spacing * 2.0));
        }
    }
    out
}

/// The parts of a line of pixels that no line drawn before runs along.
fn not_yet_drawn(chain: Vec<usize>, drawn: &[bool]) -> Vec<Vec<usize>> {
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
    parts
}

/// Marks the pixels within `gap` of a line as drawn, in a picture `w` by `h`.
fn mark_drawn(drawn: &mut [bool], part: &[usize], (w, h): (usize, usize), gap: isize) {
    for &i in part {
        let (x, y) = ((i % w) as isize, (i / w) as isize);
        for py in (y - gap).max(0)..=(y + gap).min(h as isize - 1) {
            for px in (x - gap).max(0)..=(x + gap).min(w as isize - 1) {
                drawn[py as usize * w + px as usize] = true;
            }
        }
    }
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
