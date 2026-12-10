//! The points of the shapes one draws: circles, rectangles, polygons, stars, spirals, arcs, smooth curves, text.

use super::{Path, P, SAME, TAU};

pub fn circle(c: P, r: f64) -> Vec<P> {
    ellipse(c, r, r)
}

pub fn ellipse(c: P, rx: f64, ry: f64) -> Vec<P> {
    (0..128)
        .map(|i| {
            let a = TAU * i as f64 / 128.0;
            [c[0] + rx * a.cos(), c[1] + ry * a.sin()]
        })
        .collect()
}

pub fn rect(c: P, w: f64, h: f64, corner: f64) -> Vec<P> {
    let (hw, hh) = (w.abs() / 2.0, h.abs() / 2.0);
    let r = corner.clamp(0.0, hw.min(hh));
    if r <= 0.0 {
        return vec![[c[0] - hw, c[1] - hh], [c[0] + hw, c[1] - hh], [c[0] + hw, c[1] + hh], [c[0] - hw, c[1] + hh]];
    }
    let corners = [
        ([c[0] + hw - r, c[1] - hh + r], -0.25),
        ([c[0] + hw - r, c[1] + hh - r], 0.0),
        ([c[0] - hw + r, c[1] + hh - r], 0.25),
        ([c[0] - hw + r, c[1] - hh + r], 0.5),
    ];
    let mut out = Vec::new();
    for (centre, start) in corners {
        for i in 0..=12 {
            let a = TAU * (start + 0.25 * i as f64 / 12.0);
            out.push([centre[0] + r * a.cos(), centre[1] + r * a.sin()]);
        }
    }
    out
}

pub fn polygon(c: P, r: f64, sides: usize) -> Vec<P> {
    let n = sides.clamp(3, 1000);
    (0..n)
        .map(|i| {
            let a = TAU * (0.25 + i as f64 / n as f64);
            [c[0] + r * a.cos(), c[1] + r * a.sin()]
        })
        .collect()
}

pub fn star(c: P, outer: f64, inner: f64, points: usize) -> Vec<P> {
    let n = points.clamp(3, 1000) * 2;
    (0..n)
        .map(|i| {
            let a = TAU * (0.25 + i as f64 / n as f64);
            let r = if i % 2 == 0 { outer } else { inner };
            [c[0] + r * a.cos(), c[1] + r * a.sin()]
        })
        .collect()
}

pub fn spiral(c: P, r: f64, turns: f64) -> Vec<P> {
    let turns = if turns.is_finite() { turns.clamp(-1000.0, 1000.0) } else { 1.0 };
    let steps = (turns.abs() * 72.0).ceil().max(8.0) as usize;
    (0..=steps)
        .map(|i| {
            let t = i as f64 / steps as f64;
            let a = TAU * turns * t;
            [c[0] + r * t * a.cos(), c[1] + r * t * a.sin()]
        })
        .collect()
}

pub fn arc(c: P, r: f64, start_deg: f64, sweep_deg: f64) -> Vec<P> {
    let steps = (sweep_deg.abs() / 3.0).ceil().max(4.0) as usize;
    (0..=steps)
        .map(|i| {
            let a = (start_deg + sweep_deg * i as f64 / steps as f64).to_radians();
            [c[0] + r * a.cos(), c[1] + r * a.sin()]
        })
        .collect()
}

/// A smooth curve through the given points.
pub fn smooth_curve(points: &[P]) -> Vec<P> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let at = |i: isize| points[i.clamp(0, points.len() as isize - 1) as usize];
    let mut out = Vec::new();
    for i in 0..points.len() as isize - 1 {
        let (p0, p1, p2, p3) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        for s in 0..12 {
            let t = s as f64 / 12.0;
            let f = |k: usize| {
                0.5 * (2.0 * p1[k]
                    + (p2[k] - p0[k]) * t
                    + (2.0 * p0[k] - 5.0 * p1[k] + 4.0 * p2[k] - p3[k]) * t * t
                    + (3.0 * p1[k] - p0[k] - 3.0 * p2[k] + p3[k]) * t * t * t)
            };
            out.push([f(0), f(1)]);
        }
    }
    // Shorter than three points returned early, so there is a last one.
    out.push(*points.last().unwrap());
    out
}

/// Letter outlines of `text` in Burin's own font; `height` is the capital height, `origin` the start of the baseline.
pub fn text_paths(text: &str, height: f64, origin: P) -> Vec<Path> {
    crate::fonts::text_paths(text, height, origin, &crate::fonts::TextStyle::default())
}

/// Points round a circle from `from` to `to` (both on it), the way that passes `through`.
pub(crate) fn arc_through(centre: P, r: f64, from: P, to: P, through: P) -> Vec<P> {
    let tau = std::f64::consts::TAU;
    let angle = |p: P| (p[1] - centre[1]).atan2(p[0] - centre[0]);
    let (a0, a1, am) = (angle(from), angle(to), angle(through));
    let ccw = (a1 - a0).rem_euclid(tau);
    let d = if (am - a0).rem_euclid(tau) <= ccw { ccw } else { ccw - tau };
    let d = if d.abs() < SAME { tau } else { d };
    let n = ((d.abs() / 5f64.to_radians()).ceil() as usize).max(8);
    (0..=n)
        .map(|k| {
            let t = a0 + d * k as f64 / n as f64;
            [centre[0] + r * t.cos(), centre[1] + r * t.sin()]
        })
        .collect()
}
