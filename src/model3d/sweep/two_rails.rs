//! The sweep itself: cross sections hung between two rails.

use super::sections::{profile_height, section_profile};
use super::{Rail, SweepForm};
use crate::geom::Path;
use crate::model3d::relief::Grid;

/// The swept heights over a grid like `like`: the sections spread evenly along the rails in
/// their order (one alone is used all along), blended from one to the next, hung between the
/// points at the same share of each rail's length.
pub fn sweep_grid(rail_a: &Path, rail_b: &Path, sections: &[Path], form: &SweepForm, like: &Grid) -> Option<Grid> {
    let (ra, rb) = (Rail::new(rail_a), Rail::new(rail_b));
    if ra.pts.len() < 2 || rb.pts.len() < 2 {
        return None;
    }
    let profiles: Vec<(Vec<(f64, f64)>, f64)> = sections.iter().filter_map(section_profile).collect();
    if profiles.is_empty() {
        return None;
    }
    let mut g = Grid { data: vec![0.0; like.data.len()], ..like.clone() };
    let (nx, ny, cell) = (g.nx, g.ny, g.cell);
    let stations = ((ra.length().max(rb.length()) / (cell * 0.5)).ceil() as usize).max(2);
    let m = profiles.len();
    // Where on the inner closed rail the sweep ends up, for filling the middle.
    let mut edge: Vec<f64> = Vec::new();
    for s in 0..=stations {
        let t = s as f64 / stations as f64;
        let (a, b) = (ra.at(t), rb.at(t));
        let width = (b[0] - a[0]).hypot(b[1] - a[1]);
        let (k, frac) = if m == 1 {
            (0, 0.0)
        } else {
            let at = t * (m - 1) as f64;
            let k = (at.floor() as usize).min(m - 2);
            (k, at - k as f64)
        };
        let height_at = |u: f64| -> f64 {
            let one = |p: &(Vec<(f64, f64)>, f64)| {
                let h = profile_height(&p.0, u);
                if form.scale_with_width {
                    h * width / p.1
                } else {
                    h
                }
            };
            if m == 1 {
                one(&profiles[0])
            } else {
                one(&profiles[k]) * (1.0 - frac) + one(&profiles[k + 1]) * frac
            }
        };
        let across = ((width / (cell * 0.5)).ceil() as usize).max(1);
        for j in 0..=across {
            let u = j as f64 / across as f64;
            let p = [a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u];
            let (ix, iy) = ((p[0] / cell).round(), (p[1] / cell).round());
            if ix < 0.0 || iy < 0.0 || ix >= nx as f64 || iy >= ny as f64 {
                continue;
            }
            let i = iy as usize * nx + ix as usize;
            g.data[i] = g.data[i].max(height_at(u).max(0.0) as f32);
        }
        edge.push(height_at(1.0));
        edge.push(height_at(0.0));
    }
    // Places between samples that were missed, closed in by the sweep on all four sides.
    let snapshot = g.data.clone();
    for iy in 1..ny.saturating_sub(1) {
        for ix in 1..nx.saturating_sub(1) {
            let i = iy * nx + ix;
            if snapshot[i] == 0.0 {
                let around = [snapshot[i - 1], snapshot[i + 1], snapshot[i - nx], snapshot[i + nx]];
                if around.iter().all(|h| *h > 0.0) {
                    g.data[i] = around.iter().sum::<f32>() / 4.0;
                }
            }
        }
    }
    // Fill centre: with two closed rails, the inside of the inner one is raised to the height the
    // sweep reaches along it.
    if form.fill_centre && ra.closed && rb.closed {
        let area = |r: &Rail| crate::geom::signed_area(&r.pts).abs();
        let inner_is_a = area(&ra) < area(&rb);
        let inner = if inner_is_a { rail_a } else { rail_b };
        let heights: Vec<f64> = edge.chunks(2).map(|c| if inner_is_a { c[1] } else { c[0] }).collect();
        let level = (heights.iter().sum::<f64>() / heights.len().max(1) as f64).max(0.0) as f32;
        let mask = crate::model3d::relief::raster_mask(std::slice::from_ref(inner), nx, ny, cell);
        for (h, inside) in g.data.iter_mut().zip(mask) {
            if inside && *h < level {
                *h = level;
            }
        }
    }
    if form.exact_height {
        let top = g.data.iter().copied().fold(0.0f32, f32::max);
        if top > 0.0 {
            let k = form.height as f32 / top;
            for h in &mut g.data {
                *h *= k;
            }
        }
    }
    Some(g)
}
