//! Finding the element of the drawing a click means.

use super::{arc_fit, body_of, Body, Want};
use crate::{Doc, Elem, Vector};
use burin_geometry::geom::{self, as_circle, P};

/// Which kinds of element a click may take.
struct Wanted {
    points: bool,
    lines: bool,
    circles: bool,
}

/// The nearest element found so far within reach of a click.
struct Nearest {
    reach: f64,
    best: Option<(f64, Elem)>,
}

impl Nearest {
    /// Takes `e`, `d` away, when it is within reach and nearer than what was found before.
    fn consider(&mut self, d: f64, e: Elem) {
        if d <= self.reach && self.best.is_none_or(|b| d < b.0) {
            self.best = Some((d, e));
        }
    }

    /// A circle: its centre, and the circle itself.
    fn try_circle(&mut self, v: &Vector, at: P, wanted: &Wanted) {
        let Some((c, r)) = as_circle(&v.paths[0]) else { return };
        let d = (at[0] - c[0]).hypot(at[1] - c[1]);
        if wanted.points {
            self.consider(d * 0.5, Elem::Centre { v: v.id() });
        }
        if wanted.circles {
            // Anywhere inside counts, so small holes are easy to hit;
            // when the centre can be picked too, a click right on it means the centre.
            let inside = if wanted.points { self.reach * 0.4 } else { 0.0 };
            self.consider(if d <= r { inside } else { d - r }, Elem::Round { v: v.id() });
        }
    }

    /// Arcs of one circle: its centre, the ends of each arc, and the circle they lie on.
    fn try_arcs(&mut self, v: &Vector, at: P, wanted: &Wanted) {
        let Some((c, _)) = arc_fit(v) else { return };
        if wanted.points {
            self.consider((at[0] - c[0]).hypot(at[1] - c[1]) * 0.5, Elem::Centre { v: v.id() });
            for (pi, path) in v.paths.iter().enumerate() {
                for ni in [0, path.pts.len() - 1] {
                    let q = path.pts[ni];
                    self.consider((q[0] - at[0]).hypot(q[1] - at[1]) * 0.5, Elem::Node { v: v.id(), path: pi, node: ni });
                }
            }
        }
        if wanted.circles {
            let gap = v.paths.iter().flat_map(|p| p.segments()).map(|(a, b)| geom::dist2_seg(at, a, b)).fold(f64::MAX, f64::min).sqrt();
            self.consider(gap, Elem::Round { v: v.id() });
        }
    }

    /// A shape whose points move one by one: each point, and each side.
    fn try_points_and_lines(&mut self, v: &Vector, at: P, wanted: &Wanted) {
        for (pi, path) in v.paths.iter().enumerate() {
            if wanted.points {
                for (ni, q) in path.pts.iter().enumerate() {
                    self.consider((q[0] - at[0]).hypot(q[1] - at[1]) * 0.5, Elem::Node { v: v.id(), path: pi, node: ni });
                }
            }
            if wanted.lines {
                for (si, (a, b)) in path.segments().enumerate() {
                    self.consider(geom::dist2_seg(at, a, b).sqrt(), Elem::Seg { v: v.id(), path: pi, seg: si });
                }
            }
        }
    }
}

/// The element of the drawing nearest a place, within reach, of those wanted.
pub fn element_at(doc: &Doc, at: P, reach: f64, want: Want) -> Option<Elem> {
    let mut near = Nearest { reach, best: None };
    let wanted = Wanted {
        points: matches!(want, Want::Point | Want::PointOrLine | Want::Any),
        lines: matches!(want, Want::Line | Want::LineOrCircle | Want::PointOrLine | Want::Any),
        circles: matches!(want, Want::Circle | Want::LineOrCircle | Want::Any),
    };
    for v in doc.vectors.iter().filter(|v| doc.sight().can_pick(v)) {
        match body_of(v) {
            Body::Round => near.try_circle(v, at, &wanted),
            Body::Arc => near.try_arcs(v, at, &wanted),
            Body::Rigid => {
                if wanted.points {
                    if let Some((lo, hi)) = geom::bbox(&v.paths) {
                        near.consider((at[0] - (lo[0] + hi[0]) / 2.0).hypot(at[1] - (lo[1] + hi[1]) / 2.0), Elem::Centre { v: v.id() });
                    }
                }
            }
            Body::Nodes => near.try_points_and_lines(v, at, &wanted),
        }
    }
    // The sheet's corners and sides, which a shape wins over when both are as near.
    let corners = crate::elem::sheet_corners(doc);
    for (i, c) in corners.iter().enumerate() {
        if wanted.points {
            near.consider((c[0] - at[0]).hypot(c[1] - at[1]) * 0.6, Elem::SheetCorner { corner: i });
        }
        if wanted.lines {
            let gap = geom::dist2_seg(at, *c, corners[(i + 1) % 4]).sqrt();
            near.consider(gap * 1.2, Elem::SheetEdge { side: i });
        }
    }
    near.best.map(|b| b.1)
}
