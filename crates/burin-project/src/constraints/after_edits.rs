//! Keeping the rules on the same edges, points and circles when an edit renumbers, splits or trims a shape.

use super::measuring::geom_line_gap;
use super::{body_of, node_usable, round_shape, Body, Constraint, Kind};
use crate::{Doc, Elem, Vector};
use burin_geometry::geom::{self, P};

/// Where a rule's element went after an edit.
enum Found {
    One(Elem),
    /// The pieces of a line, longest first, and whether they cover less than the old line.
    Pieces(Vec<Elem>, bool),
    Gone,
}

/// An end a trim made: of which shape, where, and what cut it there.
pub type TrimEnd = (u64, P, Elem);

/// Once an edit has changed shapes that were as `before`, moves every rule to the same edge, point
/// or circle, wherever that has gone. How many rules had nothing left to go to, and are gone; None
/// when no shape changed.
pub fn follow_edit(doc: &mut Doc, before: &[Vector]) -> Option<usize> {
    let changed: Vec<u64> = before
        .iter()
        .filter(|old| doc.vectors.iter().find(|v| v.id() == old.id()).is_none_or(|v| v.paths != old.paths))
        .map(|v| v.id())
        .collect();
    if changed.is_empty() {
        return None;
    }
    let tol = doc.job.width().max(doc.job.height()) * 1e-4;
    let mut kept: Vec<Constraint> = Vec::new();
    let mut dropped = 0;
    let mut splits: Vec<Vec<Elem>> = Vec::new();
    for rule in std::mem::take(&mut doc.constraints) {
        if !rule.items.iter().any(|e| changed.contains(&e.vector())) {
            kept.push(rule);
            continue;
        }
        match rule_after_edit(doc, before, &changed, &rule, tol, &mut splits) {
            Some(rules) => kept.extend(rules),
            None => dropped += 1,
        }
    }
    keep_pieces_in_line(&mut kept, splits);
    doc.constraints = kept;
    Some(dropped)
}

/// One rule on a shape that changed, moved onto what its elements have become: itself, or one
/// rule per piece of a line that was split; `None` when it has to go. Lines found in several
/// pieces are noted in `splits`.
fn rule_after_edit(
    doc: &Doc,
    before: &[Vector],
    changed: &[u64],
    rule: &Constraint,
    tol: f64,
    splits: &mut Vec<Vec<Elem>>,
) -> Option<Vec<Constraint>> {
    let mut items = Vec::new();
    let mut shortened = false;
    let mut pieces_of_single: Vec<Elem> = Vec::new();
    let mut lost = false;
    for e in &rule.items {
        if !changed.contains(&e.vector()) {
            items.push(*e);
            continue;
        }
        match find_again(doc, before, *e, tol) {
            Found::One(new) => items.push(new),
            Found::Pieces(pieces, was_shortened) => {
                items.push(pieces[0]);
                shortened |= was_shortened;
                if pieces.len() > 1 {
                    splits.push(pieces.clone());
                }
                if rule.items.len() == 1 {
                    pieces_of_single = pieces;
                }
            }
            Found::Gone => {
                lost = true;
                break;
            }
        }
    }
    // Keeping these would stretch the other line back to its old length.
    if lost || (shortened && matches!(rule.kind, Kind::Equal | Kind::Midpoint)) {
        return None;
    }
    let along_one_line = matches!(rule.kind, Kind::Horizontal | Kind::Vertical | Kind::Distance | Kind::DistanceX | Kind::DistanceY);
    let targets: Vec<Vec<Elem>> =
        if along_one_line && pieces_of_single.len() > 1 { pieces_of_single.iter().map(|p| vec![*p]).collect() } else { vec![items] };
    let mut out = Vec::new();
    for items in targets {
        let mut next = Constraint { items, ..rule.clone() };
        if shortened && matches!(rule.kind, Kind::Distance | Kind::DistanceX | Kind::DistanceY) {
            next.value = rule.kind.measure(doc, &next.items);
        }
        out.push(next);
    }
    Some(out)
}

/// Finds, after an edit, what a rule's element pointed at before it.
fn find_again(doc: &Doc, before: &[Vector], e: Elem, tol: f64) -> Found {
    // The sheet stays where it is through any edit of the shapes.
    if e.on_sheet() {
        return Found::One(e);
    }
    let Some(old) = before.iter().find(|v| v.id() == e.vector()) else { return Found::Gone };
    // Its own shape first, then wherever the edit may have moved it.
    // A shape that still exists keeps its own rules: another one may just happen to line up.
    let own: Vec<&Vector> = doc.vectors.iter().filter(|v| v.id() == old.id()).collect();
    let search: Vec<&Vector> = if own.is_empty() { doc.vectors.iter().collect() } else { own };
    match e {
        Elem::Node { path, node, .. } => point_again(&search, old, path, node, tol),
        Elem::Seg { path, seg, .. } => line_again(&search, old, path, seg, tol),
        Elem::Round { .. } | Elem::Centre { .. } => round_again(doc, &search, old, e, tol),
        Elem::SheetCorner { .. } | Elem::SheetEdge { .. } => Found::One(e),
    }
}

/// The circle, or the centre, that is where `old`'s was.
fn round_again(doc: &Doc, search: &[&Vector], old: &Vector, e: Elem, tol: f64) -> Found {
    if let Some((c, r)) = round_shape(old) {
        for v in search.iter().filter(|v| matches!(body_of(v), Body::Round | Body::Arc)) {
            if let Some((c2, r2)) = round_shape(v) {
                if (c[0] - c2[0]).hypot(c[1] - c2[1]) <= tol && (r - r2).abs() <= tol {
                    return Found::One(if matches!(e, Elem::Round { .. }) {
                        Elem::Round { v: v.id() }
                    } else {
                        Elem::Centre { v: v.id() }
                    });
                }
            }
        }
        return Found::Gone;
    }
    // A rigid shape's centre only means the same thing if the shape is unchanged.
    let Some(now) = doc.vectors.iter().find(|v| v.id() == old.id()) else { return Found::Gone };
    match (geom::bbox(&old.paths), geom::bbox(&now.paths)) {
        (Some(a), Some(b))
            if body_of(now) == Body::Rigid
                && (a.0[0] - b.0[0]).abs() + (a.0[1] - b.0[1]).abs() + (a.1[0] - b.1[0]).abs() + (a.1[1] - b.1[1]).abs() <= tol =>
        {
            Found::One(e)
        }
        _ => Found::Gone,
    }
}

/// Ties the ends a trim just made to the lines that cut them, so the outline stays closed
/// when the rules change later. A drawing with no rules on these shapes stays without any.
pub fn attach_trim_ends(doc: &mut Doc, pending: Vec<TrimEnd>) {
    let tol = doc.job.width().max(doc.job.height()) * 1e-4;
    for (trimmed, point, cutter) in pending {
        let cutter_id = cutter.vector();
        if !doc.constraints.iter().any(|c| c.items.iter().any(|e| e.vector() == trimmed || e.vector() == cutter_id)) {
            continue;
        }
        let node_at = |id: u64| -> Option<Elem> {
            let v = doc.vectors.iter().find(|x| x.id() == id)?;
            for (pi, q) in v.paths.iter().enumerate() {
                for (ni, x) in q.pts.iter().enumerate() {
                    if node_usable(v, pi, ni) && (x[0] - point[0]).hypot(x[1] - point[1]) <= tol {
                        return Some(Elem::Node { v: id, path: pi, node: ni });
                    }
                }
            }
            None
        };
        let Some(end) = node_at(trimmed) else { continue };
        let rule = match (node_at(cutter_id), cutter) {
            (Some(other), _) => Some((Kind::Coincident, vec![end, other])),
            (None, Elem::Seg { .. }) => Some((Kind::PointOnLine, vec![end, cutter])),
            (None, Elem::Round { .. }) => Some((Kind::PointOnCircle, vec![end, cutter])),
            _ => None,
        };
        if let Some((kind, items)) = rule {
            let exists = doc.constraints.iter().any(|c| c.kind == kind && c.items == items);
            let valid = Constraint {
                kind,
                items: items.clone(),
                value: 0.0,
                at: [0.0, 0.0],
                place: [0.0, 0.0],
                formula: String::new(),
                driven: false,
                edges: Vec::new(),
            };
            if !exists && valid.valid(doc) {
                // Two ends now joined don't also need one to stay on the other's line.
                if let (Kind::Coincident, Some(other)) = (kind, items.get(1).copied()) {
                    doc.constraints.retain(|c| !(c.kind == Kind::PointOnLine && c.items[0] == other && c.items[1].vector() == trimmed));
                }
                doc.constraints.push(valid);
            }
        }
    }
}

/// Keeps a new fillet's size when the shape it is on is under rules.
pub fn hold_fillet(doc: &mut Doc, id: u64, start: P, end: P) {
    if !doc.constraints.iter().any(|c| c.items.iter().any(|e| e.vector() == id)) {
        return;
    }
    let tol = doc.job.width().max(doc.job.height()) * 1e-6;
    let Some(v) = doc.vectors.iter().find(|x| x.id() == id) else { return };
    // The first point of the fillet, the point before it, and its last point.
    let spot = v.paths.iter().enumerate().find_map(|(pi, q)| {
        let n = q.pts.len();
        let near = |x: P, p: P| (x[0] - p[0]).hypot(x[1] - p[1]) <= tol;
        let si = q.pts.iter().position(|x| near(*x, start))?;
        let ei = q.pts.iter().position(|x| near(*x, end))?;
        let before = if si > 0 {
            si - 1
        } else if q.closed {
            n - 1
        } else {
            return None;
        };
        Some((pi, si, ei, before, q.pts[before]))
    });
    let Some((pi, si, ei, before, edge)) = spot else { return };
    let len = (start[0] - edge[0]).hypot(start[1] - edge[1]);
    if si == ei || len <= tol {
        return;
    }
    let (ux, uy) = ((start[0] - edge[0]) / len, (start[1] - edge[1]) / len);
    let (dx, dy) = (end[0] - start[0], end[1] - start[1]);
    let at = [dx * ux + dy * uy, -dx * uy + dy * ux];
    let node = |node| Elem::Node { v: id, path: pi, node };
    doc.constraints.push(Constraint {
        kind: Kind::Keep,
        items: vec![node(si), node(ei), node(before)],
        value: 0.0,
        at,
        place: [0.0, 0.0],
        formula: String::new(),
        driven: false,
        edges: Vec::new(),
    });
}

/// The pieces of a split line stay on one straight line.
fn keep_pieces_in_line(kept: &mut Vec<Constraint>, splits: Vec<Vec<Elem>>) {
    for pieces in splits {
        for other in &pieces[1..] {
            let pair = vec![pieces[0], *other];
            if !kept.iter().any(|c| c.kind == Kind::Collinear && c.items == pair) {
                kept.push(Constraint {
                    kind: Kind::Collinear,
                    items: pair,
                    value: 0.0,
                    at: [0.0, 0.0],
                    place: [0.0, 0.0],
                    formula: String::new(),
                    driven: false,
                    edges: Vec::new(),
                });
            }
        }
    }
}

/// The point that is where a point of `old` was.
fn point_again(search: &[&Vector], old: &Vector, path: usize, node: usize, tol: f64) -> Found {
    let Some(p) = old.paths.get(path).and_then(|q| q.pts.get(node)).copied() else { return Found::Gone };
    for v in search.iter().filter(|v| matches!(body_of(v), Body::Nodes | Body::Arc)) {
        for (pi, q) in v.paths.iter().enumerate() {
            let spot = q.pts.iter().enumerate().position(|(ni, x)| node_usable(v, pi, ni) && (x[0] - p[0]).hypot(x[1] - p[1]) <= tol);
            if let Some(ni) = spot {
                return Found::One(Elem::Node { v: v.id(), path: pi, node: ni });
            }
        }
    }
    Found::Gone
}

/// The stretches that lie where a line of `old` was, longest first.
fn line_again(search: &[&Vector], old: &Vector, path: usize, seg: usize, tol: f64) -> Found {
    let Some((a, b)) = old.paths.get(path).and_then(|q| q.segments().nth(seg)) else { return Found::Gone };
    let len = (b[0] - a[0]).hypot(b[1] - a[1]);
    if len <= tol {
        return Found::Gone;
    }
    let dir = [(b[0] - a[0]) / len, (b[1] - a[1]) / len];
    let mut pieces: Vec<(f64, Elem)> = Vec::new();
    for v in search.iter().filter(|v| body_of(v) == Body::Nodes) {
        for (pi, q) in v.paths.iter().enumerate() {
            for (si, (c, d)) in q.segments().enumerate() {
                if geom_line_gap(a, b, c) > tol || geom_line_gap(a, b, d) > tol {
                    continue;
                }
                let t = |p: P| (p[0] - a[0]) * dir[0] + (p[1] - a[1]) * dir[1];
                let (lo, hi) = (t(c).min(t(d)), t(c).max(t(d)));
                let overlap = hi.min(len) - lo.max(0.0);
                if overlap > tol {
                    pieces.push((overlap, Elem::Seg { v: v.id(), path: pi, seg: si }));
                }
            }
        }
        // Pieces found on this shape are the answer; another shape may only share the line.
        if !pieces.is_empty() {
            break;
        }
    }
    if pieces.is_empty() {
        return Found::Gone;
    }
    let total: f64 = pieces.iter().map(|p| p.0).sum();
    pieces.sort_by(|x, y| y.0.total_cmp(&x.0));
    Found::Pieces(pieces.into_iter().map(|p| p.1).collect(), total < len - tol)
}
