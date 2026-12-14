//! Tests of the drawing's rules; the shapes and readings they share are here.

use crate::geom::{self, as_circle, circle, rect, Path, P};
use crate::project::constraints::{definition, geom_line_gap, DimMode, Edge, Kind, Want};
use crate::project::{Elem, Prim};
use crate::ui::app::*;
use crate::ui::ui_tests::new_job as app;

mod after_trims;
mod dimensions;
mod relations;
mod sketch_form;
mod trimmed_outlines;

fn line(a: &mut App, p: P, q: P) -> u64 {
    a.work.doc.add_vector(vec![Path::open(vec![p, q])], Prim::Free)
}

fn disc(a: &mut App, c: P, r: f64) -> u64 {
    a.work.doc.add_vector(vec![Path::closed(circle(c, r))], Prim::Circle { c, r })
}

fn seg(v: u64) -> Elem {
    Elem::Seg { v, path: 0, seg: 0 }
}

fn pts(a: &App, id: u64) -> Vec<P> {
    a.work.doc.vectors.iter().find(|v| v.id() == id).unwrap().paths[0].pts.clone()
}

fn circle_of(a: &App, id: u64) -> (P, f64) {
    as_circle(&a.work.doc.vectors.iter().find(|v| v.id() == id).unwrap().paths[0]).unwrap()
}

/// A rectangle with its rules, crossed by a line, as in a real drawing.
fn ruled_plate(a: &mut App) -> (u64, u64) {
    let plate = a
        .work
        .doc
        .add_vector(vec![Path::closed(rect([5.0, 5.0], 6.0, 4.0, 0.0))], Prim::Rect { c: [5.0, 5.0], w: 6.0, h: 4.0, corner: 0.0 });
    let cutter = line(a, [5.0, 0.5], [5.0, 9.5]);
    line(a, [0.5, 5.0], [9.5, 5.0]);
    assert!(a.add_constraint(Kind::Fixed, &[Elem::Node { v: plate, path: 0, node: 0 }]));
    assert!(a.make_dimension(&[Elem::Seg { v: plate, path: 0, seg: 0 }], DimMode::Smart));
    assert!(a.make_dimension(&[Elem::Seg { v: plate, path: 0, seg: 1 }], DimMode::Smart));
    a.drawing.rules.dim.edit = None;
    a.work.selection.shapes.clear();
    (plate, cutter)
}

fn all_points(a: &App, id: u64) -> Vec<P> {
    a.work.doc.vectors.iter().find(|v| v.id() == id).unwrap().paths.iter().flat_map(|p| p.pts.iter().copied()).collect()
}
