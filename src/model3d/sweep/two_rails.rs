//! The sweep itself: cross sections hung between two rails.

use super::sections::{blended, profile_height, scale_to_height, section_profile, sections_at, Section};
use super::{Rail, SweepForm};
use crate::geometry::geom::{Path, P};
use crate::model3d::relief::Grid;

/// The cross sections hung between the two rails at one share of their lengths: the two ends,
/// how far apart they are, and which sections are blended there.
struct Span<'a> {
    a: P,
    b: P,
    width: f64,
    k: usize,
    frac: f64,
    profiles: &'a [Section],
    scale_with_width: bool,
}

impl<'a> Span<'a> {
    fn at(ra: &Rail, rb: &Rail, t: f64, profiles: &'a [Section], scale_with_width: bool) -> Span<'a> {
        let (a, b) = (ra.at(t), rb.at(t));
        let width = (b[0] - a[0]).hypot(b[1] - a[1]);
        let (k, frac) = sections_at(t, profiles.len());
        Span { a, b, width, k, frac, profiles, scale_with_width }
    }

    /// The height a share `u` of the way from the first rail to the second.
    fn height_at(&self, u: f64) -> f64 {
        let one = |p: &Section| {
            let h = profile_height(&p.0, u);
            if self.scale_with_width {
                h * self.width / p.1
            } else {
                h
            }
        };
        blended(self.profiles, self.k, self.frac, one)
    }

    /// Raises the cells of the grid under the span to its heights.
    fn hang(&self, g: &mut Grid) {
        let (nx, ny, cell) = (g.nx, g.ny, g.cell);
        let (a, b) = (self.a, self.b);
        let across = ((self.width / (cell * 0.5)).ceil() as usize).max(1);
        for j in 0..=across {
            let u = j as f64 / across as f64;
            let p = [a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u];
            let (ix, iy) = ((p[0] / cell).round(), (p[1] / cell).round());
            if ix < 0.0 || iy < 0.0 || ix >= nx as f64 || iy >= ny as f64 {
                continue;
            }
            let i = iy as usize * nx + ix as usize;
            g.data[i] = g.data[i].max(self.height_at(u).max(0.0) as f32);
        }
    }
}

/// The swept heights over a grid like `like`: the sections spread evenly along the rails in
/// their order (one alone is used all along), blended from one to the next, hung between the
/// points at the same share of each rail's length.
pub fn sweep_grid(rail_a: &Path, rail_b: &Path, sections: &[Path], form: &SweepForm, like: &Grid) -> Option<Grid> {
    let (ra, rb) = (Rail::new(rail_a), Rail::new(rail_b));
    if ra.pts.len() < 2 || rb.pts.len() < 2 {
        return None;
    }
    let profiles: Vec<Section> = sections.iter().filter_map(section_profile).collect();
    if profiles.is_empty() {
        return None;
    }
    let mut g = Grid { data: vec![0.0; like.data.len()], ..like.clone() };
    let stations = ((ra.length().max(rb.length()) / (g.cell * 0.5)).ceil() as usize).max(2);
    // Where on the inner closed rail the sweep ends up, for filling the middle.
    let mut edge: Vec<f64> = Vec::new();
    for s in 0..=stations {
        let span = Span::at(&ra, &rb, s as f64 / stations as f64, &profiles, form.scale_with_width);
        span.hang(&mut g);
        edge.push(span.height_at(1.0));
        edge.push(span.height_at(0.0));
    }
    close_gaps(&mut g);
    if form.fill_centre && ra.closed && rb.closed {
        let area = |r: &Rail| crate::geometry::geom::signed_area(&r.pts).abs();
        let inner_is_a = area(&ra) < area(&rb);
        let heights: Vec<f64> = edge.chunks(2).map(|c| if inner_is_a { c[1] } else { c[0] }).collect();
        fill_centre(&mut g, if inner_is_a { rail_a } else { rail_b }, &heights);
    }
    if form.exact_height {
        scale_to_height(&mut g, form.height);
    }
    Some(g)
}

/// Places between samples that were missed, closed in by the sweep on all four sides.
fn close_gaps(g: &mut Grid) {
    let (nx, ny) = (g.nx, g.ny);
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
}

/// Fill centre: with two closed rails, the inside of the inner one is raised to the height the
/// sweep reaches along it, `heights` at each station.
fn fill_centre(g: &mut Grid, inner: &Path, heights: &[f64]) {
    let level = (heights.iter().sum::<f64>() / heights.len().max(1) as f64).max(0.0) as f32;
    let mask = crate::model3d::relief::raster_mask(std::slice::from_ref(inner), g.nx, g.ny, g.cell);
    for (h, inside) in g.data.iter_mut().zip(mask) {
        if inside && *h < level {
            *h = level;
        }
    }
}
