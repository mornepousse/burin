//! Cross sections carried along each rail at their own size, woven where rails cross.

use super::sections::{profile_height, section_profile};
use super::weave::weave_crossings;
use super::{ExtrudeForm, Piece, Rail};
use crate::geom::Path;
use crate::model3d::relief::Grid;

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
    let profiles: Vec<(Vec<(f64, f64)>, f64)> = sections.iter().filter_map(section_profile).collect();
    let piece = if profiles.is_empty() { piece } else { None };
    if (profiles.is_empty() && piece.is_none()) || rails.is_empty() {
        return None;
    }
    let crossings = if form.weave { weave_crossings(rails) } else { vec![Vec::new(); rails.len()] };
    let mut g = Grid { data: vec![0.0; like.data.len()], ..like.clone() };
    let (nx, ny, cell) = (g.nx, g.ny, g.cell);
    let m = profiles.len();
    let widest = match piece {
        Some(p) => p.width,
        None => profiles.iter().map(|p| p.1).fold(0.0, f64::max),
    };
    for (ri, path) in rails.iter().enumerate() {
        let rail = Rail::new(path);
        let total = rail.length();
        if total <= 0.0 {
            continue;
        }
        let n = rail.pts.len();
        let segs = n - 1;
        let dir = |k: usize| {
            let (a, b) = (rail.pts[k], rail.pts[k + 1]);
            let l = (b[0] - a[0]).hypot(b[1] - a[1]).max(crate::geom::NIL);
            [(b[0] - a[0]) / l, (b[1] - a[1]) / l]
        };
        // The best place on the rail for each cell: |offset| and (offset, distance along).
        let mut best: Vec<Option<(f64, f64, f64)>> = vec![None; nx * ny];
        for k in 0..segs {
            let (a, b) = (rail.pts[k], rail.pts[k + 1]);
            let t = dir(k);
            let len = rail.along[k + 1] - rail.along[k];
            if len <= crate::geom::NIL {
                continue;
            }
            let nrm = [-t[1], t[0]];
            // The lines halving the corners at each end, for sharp corners.
            let prev = if k > 0 {
                Some(dir(k - 1))
            } else if rail.closed {
                Some(dir(segs - 1))
            } else {
                None
            };
            let next = if k + 1 < segs {
                Some(dir(k + 1))
            } else if rail.closed {
                Some(dir(0))
            } else {
                None
            };
            let reach = widest / 2.0 + cell;
            let lo = [a[0].min(b[0]) - reach * 3.0, a[1].min(b[1]) - reach * 3.0];
            let hi = [a[0].max(b[0]) + reach * 3.0, a[1].max(b[1]) + reach * 3.0];
            let (x0, x1) = ((lo[0] / cell).floor().max(0.0) as usize, ((hi[0] / cell).ceil() as usize).min(nx - 1));
            let (y0, y1) = ((lo[1] / cell).floor().max(0.0) as usize, ((hi[1] / cell).ceil() as usize).min(ny - 1));
            for iy in y0..=y1 {
                for ix in x0..=x1 {
                    let p = [ix as f64 * cell - a[0], iy as f64 * cell - a[1]];
                    let along = p[0] * t[0] + p[1] * t[1];
                    let off = p[0] * nrm[0] + p[1] * nrm[1];
                    if off.abs() > widest / 2.0 {
                        continue;
                    }
                    let inside = if form.sharp_corners {
                        // Ahead of the halving line at the start, behind the one at the end.
                        let start_ok = match prev {
                            Some(pd) => {
                                let h = [t[0] + pd[0], t[1] + pd[1]];
                                p[0] * h[0] + p[1] * h[1] >= 0.0
                            }
                            None => along >= 0.0,
                        };
                        let pe = [p[0] - (b[0] - a[0]), p[1] - (b[1] - a[1])];
                        let end_ok = match next {
                            Some(nd) => {
                                let h = [t[0] + nd[0], t[1] + nd[1]];
                                pe[0] * h[0] + pe[1] * h[1] <= 0.0
                            }
                            None => along <= len,
                        };
                        start_ok && end_ok
                    } else {
                        along >= 0.0 && along <= len
                    };
                    let (off, along) = if inside {
                        (off, along.clamp(0.0, len))
                    } else if !form.sharp_corners {
                        // Round corners: the distance to the corner point itself, on joints only.
                        let joint = if along < 0.0 && (k > 0 || rail.closed) {
                            Some((a, 0.0))
                        } else if along > len && (k + 1 < segs || rail.closed) {
                            Some((b, len))
                        } else {
                            None
                        };
                        match joint {
                            Some((q, at)) => {
                                let d = (ix as f64 * cell - q[0]).hypot(iy as f64 * cell - q[1]);
                                (d * off.signum(), at)
                            }
                            None => continue,
                        }
                    } else {
                        continue;
                    };
                    let i = iy * nx + ix;
                    if best[i].is_none_or(|b| off.abs() < b.0) {
                        best[i] = Some((off.abs(), off, rail.along[k] + along));
                    }
                }
            }
        }
        for (i, b) in best.iter().enumerate() {
            let Some((_, off, at)) = *b else { continue };
            let t = at / total;
            let (k, frac) = if m <= 1 {
                (0, 0.0)
            } else {
                let s = t * (m - 1) as f64;
                let k = (s.floor() as usize).min(m - 2);
                (k, s - k as f64)
            };
            let one = |p: &(Vec<(f64, f64)>, f64)| if off.abs() <= p.1 / 2.0 { profile_height(&p.0, 0.5 + off / p.1) } else { 0.0 };
            let mut h = if let Some(p) = piece {
                p.height_at(at, off, total, form)
            } else if m == 1 {
                one(&profiles[0])
            } else {
                one(&profiles[k]) * (1.0 - frac) + one(&profiles[k + 1]) * frac
            };
            // Weaving: up or down near each crossing, easing over the section's width.
            for &(cross, over) in &crossings[ri] {
                let d = (at - cross).abs();
                let ease = widest * 1.5;
                if d < ease {
                    let w = 0.5 * (1.0 + (std::f64::consts::PI * d / ease).cos());
                    let k = if over { form.over } else { form.under };
                    h *= 1.0 + (k - 1.0) * w;
                }
            }
            g.data[i] = g.data[i].max(h.max(0.0) as f32);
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
