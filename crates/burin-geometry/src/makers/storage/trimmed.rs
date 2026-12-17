//! A piece's outline with a region taken off it: the top cut to a slope or stairs, a scoop for a jar.

use crate::geom::{boolean, signed_area, BoolOp, Path, P};

/// How far past the ends of a profile and above it the region taken off reaches, in mm.
const BEYOND: f64 = 1.0;

/// How near a point of the result must be to a point of the outline to be that point again, in mm: the
/// overlay works in single precision.
const SNAP: f64 = 1e-4;

/// The outline with everything above the `profile` taken off: a line from left to right, as
/// (along, height) points. The largest piece left, anticlockwise; the outline itself if nothing is.
pub(in crate::makers) fn below(outline: &[P], profile: &[P]) -> Vec<P> {
    let (Some(first), Some(last)) = (profile.first(), profile.last()) else { return outline.to_vec() };
    let top = outline.iter().map(|p| p[1]).fold(f64::MIN, f64::max) + BEYOND;
    let mut region = vec![[first[0] - BEYOND, first[1]]];
    region.extend_from_slice(profile);
    region.extend([[last[0] + BEYOND, last[1]], [last[0] + BEYOND, top], [first[0] - BEYOND, top]]);
    taken_off(outline, region)
}

/// The outline with a circle taken off it.
pub(super) fn without_circle(outline: &[P], centre: P, radius: f64) -> Vec<P> {
    taken_off(outline, crate::geom::circle(centre, radius))
}

/// The largest piece of the outline left without `region`, anticlockwise.
fn taken_off(outline: &[P], region: Vec<P>) -> Vec<P> {
    let left = boolean(&[Path::closed(outline.to_vec())], &[Path::closed(region)], BoolOp::Subtract);
    let biggest = left.into_iter().max_by(|a, b| signed_area(&a.pts).abs().total_cmp(&signed_area(&b.pts).abs()));
    let Some(Path { mut pts, .. }) = biggest else { return outline.to_vec() };
    if signed_area(&pts) < 0.0 {
        pts.reverse();
    }
    pts.iter().map(|p| *outline.iter().find(|q| (q[0] - p[0]).abs() < SNAP && (q[1] - p[1]).abs() < SNAP).unwrap_or(p)).collect()
}
