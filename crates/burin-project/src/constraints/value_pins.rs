//! What stays put when a dimension gets a new value.
//!
//! The left (or lower) side stays and the right (or upper) side moves, whatever order the
//! dimension was made in; a line keeps its left (or lower) end and grows right (or up). Shapes
//! outside the dimension stay put unless a rule makes them follow.

use super::{Kind, Pins};
use crate::{Doc, Elem};

/// What holds still while the value changes.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Stay {
    /// The sheet: it never moves anyway.
    Sheet,
    /// A whole shape.
    Shape(u64),
    /// One point of the shape that moves.
    Point((u64, usize, usize)),
    /// Nothing in particular: a circle's size, measured on itself.
    Nothing,
}

/// The pins to try in turn when dimension `i` gets a new value: first only the moving shape
/// is free, then the shapes tied to it may follow, then anything may.
pub fn value_change_pins(doc: &Doc, i: usize) -> Vec<Pins> {
    let Some(rule) = doc.constraints.get(i) else { return vec![Pins::default()] };
    let Some((stay, moving)) = stay_and_move(doc, rule.kind, &rule.items) else { return vec![Pins::default()] };
    let others: Vec<u64> = doc.vectors.iter().map(|v| v.id()).filter(|&id| id != moving).collect();
    let point = match stay {
        Stay::Point(p) => Some(p),
        _ => None,
    };
    let only_stay = match stay {
        Stay::Shape(s) => Pins { vectors: vec![s], ..Pins::default() },
        Stay::Point(p) => Pins { node: Some(p), ..Pins::default() },
        Stay::Sheet | Stay::Nothing => Pins::default(),
    };
    vec![Pins { vectors: others, node: point, ..Pins::default() }, only_stay, Pins::default()]
}

/// What stays and which shape moves, for the dimensions where that is clear.
fn stay_and_move(doc: &Doc, kind: Kind, items: &[Elem]) -> Option<(Stay, u64)> {
    match (kind, items) {
        (Kind::Diameter | Kind::Radius, [e]) => Some((Stay::Nothing, e.vector())),
        (Kind::Distance, [line @ Elem::Seg { v, path, seg }]) => {
            let (a, b) = line.line_in(doc)?;
            let next = doc.vectors.iter().find(|x| x.id() == *v)?.paths.get(*path)?.pts.len();
            let end = (seg + 1) % next.max(1);
            let keep = if first_is_lower(a, b, None) { *seg } else { end };
            Some((Stay::Point((*v, *path, keep)), *v))
        }
        (Kind::Distance | Kind::DistanceX | Kind::DistanceY | Kind::LineDistance, [p, q]) => {
            if p.on_sheet() || q.on_sheet() {
                let shape = if p.on_sheet() { q } else { p };
                return (!shape.on_sheet()).then_some((Stay::Sheet, shape.vector()));
            }
            let axis = match kind {
                Kind::DistanceX => Some(0),
                Kind::DistanceY => Some(1),
                _ => None,
            };
            let (stay, go) = if first_is_lower(p.point_in(doc)?, q.point_in(doc)?, axis) { (p, q) } else { (q, p) };
            if stay.vector() != go.vector() {
                return Some((Stay::Shape(stay.vector()), go.vector()));
            }
            // Two points of one shape: the lower one holds, the shape stretches.
            match *stay {
                Elem::Node { v, path, node } => Some((Stay::Point((v, path, node)), v)),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Whether `a` is the left one (or the lower one, for points one above the other); along
/// `axis` only when given.
pub(super) fn first_is_lower(a: [f64; 2], b: [f64; 2], axis: Option<usize>) -> bool {
    match axis {
        Some(k) => a[k] <= b[k],
        None if (a[0] - b[0]).abs() > 1e-6 => a[0] < b[0],
        None => a[1] <= b[1],
    }
}
