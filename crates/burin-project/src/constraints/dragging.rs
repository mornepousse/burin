//! Dragging a point, a line or a circle of a drawing under rules: it goes as far as they allow.

use super::{collapses, solve, Pins};
use crate::{Doc, Elem, Prim};
use burin_geometry::geom::{self, as_circle, Path, P};

/// Moves part of a drawing from one place to another, as far as the rules let it go.
pub fn drag_element(doc: &mut Doc, e: Elem, from: P, to: P) {
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    let mut trial = doc.clone();
    let Some(v) = trial.vectors.iter_mut().find(|v| v.id() == e.vector()) else { return };
    let mut pins = Pins::default();
    match e {
        Elem::Node { v: id, path, node } => {
            let Some(p) = v.paths.get_mut(path).and_then(|p| p.pts.get_mut(node)) else { return };
            *p = to;
            v.forget_drawn_as();
            pins.node = Some((id, path, node));
        }
        Elem::Seg { v: id, path, seg } => {
            let Some(p) = v.paths.get_mut(path) else { return };
            let n = p.pts.len();
            if n < 2 {
                return;
            }
            let next = (seg + 1) % n;
            for i in [seg, next] {
                p.pts[i] = [p.pts[i][0] + dx, p.pts[i][1] + dy];
                pins.also.push((id, path, i));
            }
            v.forget_drawn_as();
        }
        Elem::Centre { v: id } => {
            v.shift(dx, dy);
            pins.vectors.push(id);
        }
        Elem::Round { v: id } => {
            // Dragging the edge of a circle changes its size.
            let [only] = v.paths.as_slice() else { return };
            let Some((c, _)) = as_circle(only) else { return };
            let r = (to[0] - c[0]).hypot(to[1] - c[1]).max(geom::NEAR);
            v.paths = vec![Path::closed(geom::circle(c, r))];
            v.set_prim(Prim::Circle { c, r });
            pins.vectors.push(id);
        }
        Elem::SheetCorner { .. } | Elem::SheetEdge { .. } => return,
    }
    // First with the dragged part exactly under the pointer; failing that, the rules place it
    // as close as they allow. If nothing works it stays where it was.
    let mut exact = trial.clone();
    if solve(&mut exact, &pins) && !collapses(doc, &exact) {
        *doc = exact;
    } else if solve(&mut trial, &Pins::default()) && !collapses(doc, &trial) {
        *doc = trial;
    }
}
