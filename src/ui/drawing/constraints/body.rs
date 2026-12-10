//! What a shape is to the rules: a circle, arcs of one, points that move one by one, or a block that moves whole.

use crate::geom::as_circle;
use crate::geom::{self, Path, P};
use crate::ui::app::*;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Body {
    Round,
    /// Open arcs of one circle: a centre, a radius and the two ends of each arc.
    Arc,
    Nodes,
    Rigid,
}

pub(super) fn body_of(v: &Vector) -> Body {
    if let [only] = v.paths.as_slice() {
        if as_circle(only).is_some() {
            return Body::Round;
        }
    }
    if arc_fit(v).is_some() {
        return Body::Arc;
    }
    let total: usize = v.paths.iter().map(|p| p.pts.len()).sum();
    let plain = match v.prim.kind() {
        Prim::Free | Prim::Polygon { .. } | Prim::Star { .. } => true,
        Prim::Rect { corner, .. } => *corner <= 0.0,
        _ => false,
    };
    if plain && total <= 160 {
        Body::Nodes
    } else {
        Body::Rigid
    }
}

/// Whether a rule can hold on to this point of a shape.
pub(super) fn node_usable(v: &Vector, path: usize, node: usize) -> bool {
    let Some(p) = v.paths.get(path) else { return false };
    match body_of(v) {
        Body::Nodes => node < p.pts.len(),
        Body::Arc => node == 0 || node + 1 == p.pts.len(),
        _ => false,
    }
}

/// The centre and radius of a shape that is a circle, or arcs of one.
pub(in crate::ui::drawing) fn round_shape(v: &Vector) -> Option<(P, f64)> {
    if let [only] = v.paths.as_slice() {
        if let Some(found) = as_circle(only) {
            return Some(found);
        }
    }
    arc_fit(v)
}

/// The centre and radius when a shape is made only of open arcs of one circle.
pub(super) fn arc_fit(v: &Vector) -> Option<(P, f64)> {
    let first = v.paths.first()?;
    if first.closed || first.pts.len() < 6 {
        return None;
    }
    let (a, b, c) = (first.pts[0], first.pts[first.pts.len() / 2], first.pts[first.pts.len() - 1]);
    let d = 2.0 * (a[0] * (b[1] - c[1]) + b[0] * (c[1] - a[1]) + c[0] * (a[1] - b[1]));
    if d.abs() < geom::SAME {
        return None;
    }
    let (sa, sb, sc) = (a[0] * a[0] + a[1] * a[1], b[0] * b[0] + b[1] * b[1], c[0] * c[0] + c[1] * c[1]);
    let centre = [
        (sa * (b[1] - c[1]) + sb * (c[1] - a[1]) + sc * (a[1] - b[1])) / d,
        (sa * (c[0] - b[0]) + sb * (a[0] - c[0]) + sc * (b[0] - a[0])) / d,
    ];
    let r = (a[0] - centre[0]).hypot(a[1] - centre[1]);
    let round = v.paths.iter().all(|p| {
        !p.closed && p.pts.len() >= 2 && p.pts.iter().all(|q| ((q[0] - centre[0]).hypot(q[1] - centre[1]) - r).abs() <= r * 0.004)
    });
    round.then_some((centre, r))
}

pub(super) fn arc_fit_path(path: &Path) -> Option<(P, f64)> {
    let probe = Vector {
        id: 0,
        paths: vec![path.clone()],
        layer: 0,
        prim: Prim::Free,
        construction: false,
        members: Vec::new(),
        dimension: None,
        on_curve: None,
        turn: 0.0,
        piece: None,
        face: 0,
        sheet: 0,
    };
    arc_fit(&probe)
}
