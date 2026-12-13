//! Rounding a corner: finding it, working out the fillet, showing it beforehand.

use super::Shapes;
use crate::{FilletMark, Fillets, Sight, Vector};
use burin_geometry::geom::{self, corner_points, round_corner, FilletKind, RoundedCorner, P};

/// A fillet worked out: the path's new points, the arc alone, and where it starts and ends.
pub struct FilletPlan {
    vi: usize,
    pi: usize,
    pts: Vec<P>,
    arc: Vec<P>,
    pub start: P,
    pub end: P,
}

impl FilletPlan {
    /// Works out a fillet at the corner under `at`: the shape's new points.
    pub fn at(shapes: &[Vector], sight: Sight, at: P, reach: f64, radius: f64, kind: FilletKind) -> Result<FilletPlan, &'static str> {
        let Some((vi, pi, i)) = fillet_corner(shapes, sight, at, reach) else {
            return Err(burin_base::i18n::tr("Click on a corner of a shape."));
        };
        let path = &shapes[vi].paths[pi];
        let n = path.pts.len();
        if !path.closed && (i == 0 || i == n - 1) || n < 3 {
            return Err(burin_base::i18n::tr("That point is the end of a line, not a corner."));
        }
        // A rounded corner between curves too: where the two sides, moved in by the radius, meet
        // is the arc's centre, and the arc touches each side at the foot from there.
        if kind == FilletKind::Normal {
            if let Some((pts, arc)) = round_corner(&path.pts, path.closed, i, radius) {
                // A rounded corner's arc always has its two ends.
                if let (Some(&start), Some(&end)) = (arc.first(), arc.last()) {
                    return Ok(FilletPlan { vi, pi, start, end, arc, pts });
                }
            }
        }
        let (a, c, b) = (path.pts[(i + n - 1) % n], path.pts[i], path.pts[(i + 1) % n]);
        // A T-bone goes along the side the click is nearer to: clicking a little on one side of the
        // corner or the other chooses.
        let t_on_first = geom::dist2_seg(at, c, a) < geom::dist2_seg(at, c, b);
        let replacement = corner_points(a, c, b, radius, kind, t_on_first).unwrap_or_default();
        let (Some(&start), Some(&end)) = (replacement.first(), replacement.last()) else {
            return Err(burin_base::i18n::tr("That corner is too small or too flat for this radius."));
        };
        let mut pts = path.pts.clone();
        pts.splice(i..=i, replacement.clone());
        Ok(FilletPlan { vi, pi, pts, arc: replacement, start, end })
    }

    /// Rounds the corner. The shape it is on.
    pub fn apply(self, shapes: &mut Shapes, fillets: &mut Fillets, kind: FilletKind, radius: f64) -> u64 {
        // What the corner was, kept so a click on it later can put it back or change the fillet.
        let id = shapes[self.vi].id();
        let old = shapes[self.vi].paths[self.pi].pts.clone();
        if let Some(mark) = FilletMark::between(id, self.pi, &old, &self.pts, kind, radius) {
            fillets.push(mark);
        }
        let v = &mut shapes[self.vi];
        v.paths[self.pi].pts = self.pts;
        v.forget_drawn_as();
        id
    }
}

/// The corner under a click (where, and within what reach) and the rounded corner it would make
/// there, to show beforehand.
pub fn fillet_preview(
    shapes: &[Vector],
    sight: Sight,
    fillets: &Fillets,
    click: (P, f64),
    radius: f64,
    kind: FilletKind,
) -> Option<(P, Option<Vec<P>>)> {
    let (at, reach) = click;
    // A corner rounded before: what a click gives back (the corner as it was).
    if let Some(m) = fillets.at(shapes, sight, at, reach) {
        return fillets.preview(shapes, m, at);
    }
    // Any other rounded corner, from a file or rounded and then turned or resized: its sharp corner.
    if let Some(found) = RoundedCornerOf::under(shapes, sight, at, reach) {
        return Some(found.preview(shapes));
    }
    let (vi, pi, i) = fillet_corner(shapes, sight, at, reach)?;
    let corner = shapes[vi].paths[pi].pts[i];
    let arc = FilletPlan::at(shapes, sight, at, reach, radius, kind).ok().map(|p| p.arc);
    Some((corner, arc))
}

/// A rounded corner of one of the shapes, found by its shape: whoever rounded it, and however the
/// shape was moved, turned or resized since.
pub struct RoundedCornerOf {
    vi: usize,
    pi: usize,
    corner: RoundedCorner,
}

impl RoundedCornerOf {
    /// The rounded corner nearest a click at `at`, within `reach`, on a shape that can be picked.
    pub fn under(shapes: &[Vector], sight: Sight, at: P, reach: f64) -> Option<RoundedCornerOf> {
        let mut best: Option<(f64, RoundedCornerOf)> = None;
        for (vi, v) in shapes.iter().enumerate().filter(|(_, v)| sight.can_pick(v)) {
            for (pi, path) in v.paths.iter().enumerate() {
                let Some(corner) = RoundedCorner::under(&path.pts, path.closed, at, reach) else { continue };
                let gap = corner.points(&path.pts).windows(2).map(|w| geom::dist2_seg(at, w[0], w[1])).fold(f64::MAX, f64::min);
                if best.as_ref().is_none_or(|b| gap < b.0) {
                    best = Some((gap, RoundedCornerOf { vi, pi, corner }));
                }
            }
        }
        best.map(|(_, found)| found)
    }

    /// The radius it is rounded by.
    pub fn radius(&self) -> f64 {
        self.corner.radius()
    }

    /// What putting it back sharp would draw: the sharp corner, and the sides meeting there.
    fn preview(&self, shapes: &[Vector]) -> (P, Option<Vec<P>>) {
        let pts = self.corner.points(&shapes[self.vi].paths[self.pi].pts);
        let sides = match (pts.first(), pts.last()) {
            (Some(&a), Some(&b)) => Some(vec![a, self.corner.corner(), b]),
            _ => None,
        };
        (self.corner.corner(), sides)
    }

    /// Puts the corner back sharp. The sharp corner.
    pub fn sharpen(self, shapes: &mut [Vector]) -> P {
        let v = &mut shapes[self.vi];
        let path = &mut v.paths[self.pi];
        path.pts = self.corner.sharpened(&path.pts);
        v.forget_drawn_as();
        self.corner.corner()
    }
}

/// The corner a click at `at` takes: the nearest real corner (a turn of more than a few degrees)
/// within reach, else the nearest point. Shapes drawn as many short pieces (curves) have points
/// all along them, which aren't corners.
fn fillet_corner(shapes: &[Vector], sight: Sight, at: P, reach: f64) -> Option<(usize, usize, usize)> {
    let mut sharp: Option<(f64, usize, usize, usize)> = None;
    let mut any: Option<(f64, usize, usize, usize)> = None;
    for (vi, v) in shapes.iter().enumerate() {
        if !sight.can_pick(v) {
            continue;
        }
        for (pi, path) in v.paths.iter().enumerate() {
            let n = path.pts.len();
            for (i, q) in path.pts.iter().enumerate() {
                let d = (q[0] - at[0]).hypot(q[1] - at[1]);
                if d > reach * 1.6 {
                    continue;
                }
                if d <= reach && any.is_none_or(|b| d < b.0) {
                    any = Some((d, vi, pi, i));
                }
                if n < 3 || !path.closed && (i == 0 || i == n - 1) {
                    continue;
                }
                let (a, b) = (path.pts[(i + n - 1) % n], path.pts[(i + 1) % n]);
                let (u, w) = ([q[0] - a[0], q[1] - a[1]], [b[0] - q[0], b[1] - q[1]]);
                let turn = (u[0] * w[1] - u[1] * w[0]).atan2(u[0] * w[0] + u[1] * w[1]).abs();
                if turn > 12f64.to_radians() && sharp.is_none_or(|b| d < b.0) {
                    sharp = Some((d, vi, pi, i));
                }
            }
        }
    }
    sharp.or(any).map(|(_, vi, pi, i)| (vi, pi, i))
}
