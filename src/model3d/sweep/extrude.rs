//! Cross sections carried along each rail at their own size, woven where rails cross.

use super::sections::{blended, profile_height, scale_to_height, section_profile, sections_at, Section};
use super::stretch::Stretch;
use super::weave::weave_crossings;
use super::{ExtrudeForm, Piece, Rail};
use crate::geometry::geom::Path;
use crate::model3d::relief::Grid;

/// What is carried along the rails: the cross sections, or the component standing for them.
struct Carried<'a> {
    profiles: &'a [Section],
    piece: Option<&'a Piece>,
    form: &'a ExtrudeForm,
}

impl Carried<'_> {
    /// The height at a distance `at` along a rail of length `total`, `off` to its side.
    fn height(&self, at: f64, off: f64, total: f64) -> f64 {
        let t = at / total;
        let (k, frac) = sections_at(t, self.profiles.len());
        let one = |p: &Section| if off.abs() <= p.1 / 2.0 { profile_height(&p.0, 0.5 + off / p.1) } else { 0.0 };
        if let Some(p) = self.piece {
            p.height_at(at, off, total, self.form)
        } else {
            blended(self.profiles, k, frac, one)
        }
    }
}

/// The heights of cross sections carried along each rail at their own size, centred on it. With
/// sharp corners each straight piece of a rail reaches out to the lines halving its corners;
/// otherwise the shape rounds the outside of a corner. With weaving, each rail is raised where it
/// goes over a crossing and lowered where it goes under, easing in over the section's width.
#[cfg(test)]
pub(super) fn extrude_grid(rails: &[Path], sections: &[Path], form: &ExtrudeForm, like: &Grid) -> Option<Grid> {
    extrude_with(rails, sections, None, form, like)
}

/// The same, with a component as the cross section when `piece` is given and no section is.
pub fn extrude_with(rails: &[Path], sections: &[Path], piece: Option<&Piece>, form: &ExtrudeForm, like: &Grid) -> Option<Grid> {
    let profiles: Vec<Section> = sections.iter().filter_map(section_profile).collect();
    let piece = if profiles.is_empty() { piece } else { None };
    if (profiles.is_empty() && piece.is_none()) || rails.is_empty() {
        return None;
    }
    let crossings = if form.weave { weave_crossings(rails) } else { vec![Vec::new(); rails.len()] };
    let mut g = Grid { data: vec![0.0; like.data.len()], ..like.clone() };
    let widest = match piece {
        Some(p) => p.width,
        None => profiles.iter().map(|p| p.1).fold(0.0, f64::max),
    };
    let carried = Carried { profiles: &profiles, piece, form };
    for (ri, path) in rails.iter().enumerate() {
        let rail = Rail::new(path);
        let total = rail.length();
        if total <= 0.0 {
            continue;
        }
        let best = nearest_on_rail(&rail, widest, form.sharp_corners, &g);
        for (i, b) in best.iter().enumerate() {
            let Some((_, off, at)) = *b else { continue };
            let h = woven(carried.height(at, off, total), at, &crossings[ri], widest, form);
            g.data[i] = g.data[i].max(h.max(0.0) as f32);
        }
    }
    if form.exact_height {
        scale_to_height(&mut g, form.height);
    }
    Some(g)
}

/// The best place on the rail for each cell of a grid like `g`: |offset| and (offset, distance along).
fn nearest_on_rail(rail: &Rail, widest: f64, sharp: bool, g: &Grid) -> Vec<Option<(f64, f64, f64)>> {
    let (nx, ny, cell) = (g.nx, g.ny, g.cell);
    let mut best: Vec<Option<(f64, f64, f64)>> = vec![None; nx * ny];
    for k in 0..rail.pts.len() - 1 {
        let Some(stretch) = Stretch::of(rail, k) else { continue };
        let (a, b) = (stretch.a, stretch.b);
        let reach = widest / 2.0 + cell;
        let lo = [a[0].min(b[0]) - reach * 3.0, a[1].min(b[1]) - reach * 3.0];
        let hi = [a[0].max(b[0]) + reach * 3.0, a[1].max(b[1]) + reach * 3.0];
        let (x0, x1) = ((lo[0] / cell).floor().max(0.0) as usize, ((hi[0] / cell).ceil() as usize).min(nx - 1));
        let (y0, y1) = ((lo[1] / cell).floor().max(0.0) as usize, ((hi[1] / cell).ceil() as usize).min(ny - 1));
        for iy in y0..=y1 {
            for ix in x0..=x1 {
                let Some((off, along)) = stretch.place([ix as f64 * cell, iy as f64 * cell], widest, sharp) else { continue };
                let i = iy * nx + ix;
                if best[i].is_none_or(|b| off.abs() < b.0) {
                    best[i] = Some((off.abs(), off, rail.along[k] + along));
                }
            }
        }
    }
    best
}

/// Weaving: up or down near each crossing, easing over the section's width.
fn woven(mut h: f64, at: f64, crossings: &[(f64, bool)], widest: f64, form: &ExtrudeForm) -> f64 {
    for &(cross, over) in crossings {
        let d = (at - cross).abs();
        let ease = widest * 1.5;
        if d < ease {
            let w = 0.5 * (1.0 + (std::f64::consts::PI * d / ease).cos());
            let k = if over { form.over } else { form.under };
            h *= 1.0 + (k - 1.0) * w;
        }
    }
    h
}
