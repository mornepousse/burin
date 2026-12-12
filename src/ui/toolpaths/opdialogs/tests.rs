//! Tests of the pass list and of picking shapes by kind.

use super::passes_dialog::passes_by_count;
use super::passes_dialog::passes_by_depth;
use super::passes_dialog::tidy_passes;
use super::*;
use crate::cam::toolpath::VectorFilter;
use crate::geom::{circle, rect, Path};
use crate::project::{Layer, Prim};

#[test]
fn a_list_of_passes_stays_ordered_and_ends_at_full_depth() {
    let mut l = vec![0.6, 0.2, 0.2, 1.4, 0.0, 1.0];
    tidy_passes(&mut l, 0.0, 1.0);
    assert_eq!(l, [0.2, 0.6, 1.0]);
}

#[test]
fn passes_fill_by_the_tools_depth_or_by_number() {
    assert_eq!(passes_by_count(0.0, 1.0, 4), [0.25, 0.5, 0.75, 1.0]);
    let even = passes_by_depth(0.0, 1.0, 0.3, false);
    assert_eq!(even.len(), 4);
    assert!((even[0] - 0.25).abs() < 1e-9, "shared evenly: {even:?}");
    let exact = passes_by_depth(0.0, 1.0, 0.3, true);
    assert!((exact[0] - 0.3).abs() < 1e-9 && (exact[2] - 0.9).abs() < 1e-9 && exact[3] == 1.0, "{exact:?}");
    // From a start depth too.
    assert_eq!(passes_by_count(1.0, 3.0, 2), [2.0, 3.0]);
}

#[test]
fn filters_choose_shapes_by_kind_size_and_layer() {
    let mut a = App::for_tests();
    a.new_file();
    a.work.doc.layers.push(Layer::named("deux"));
    let hole = a.work.doc.add_vector(vec![Path::closed(circle([2.0, 2.0], 0.125))], Prim::Free);
    let big = a.work.doc.add_vector(vec![Path::closed(circle([5.0, 5.0], 1.0))], Prim::Free);
    let plate = a.work.doc.add_vector(vec![Path::closed(rect([5.0, 5.0], 8.0, 8.0, 0.0))], Prim::Free);
    a.work.doc.active_layer = 1;
    let line = a.work.doc.add_vector(vec![Path::open(vec![[0.0, 0.0], [1.0, 1.0]])], Prim::Free);
    a.work.doc.active_layer = 0;
    let base = VectorFilter { closed: false, open: false, ..VectorFilter::default() };
    let check =
        |a: &App, f: &VectorFilter, want: &[u64]| assert_eq!(a.work.doc.vectors.filter_ids(f, 0.25, a.work.doc.sight()), want, "{f:?}");
    check(&a, &base, &[]);
    check(&a, &VectorFilter { open: true, ..base.clone() }, &[line]);
    check(&a, &VectorFilter { closed: true, ..base.clone() }, &[hole, big, plate]);
    let circles = VectorFilter { closed: true, only_circles: true, ..base.clone() };
    check(&a, &circles, &[hole, big]);
    check(&a, &VectorFilter { circle_match: 1, tolerance: 0.01, ..circles.clone() }, &[hole]);
    check(&a, &VectorFilter { circle_match: 2, diameter: 2.0, tolerance: 0.01, ..circles.clone() }, &[big]);
    // Only some layers.
    let on_second = VectorFilter { open: true, closed: true, visible_layers: false, layers: vec![1], ..base.clone() };
    check(&a, &on_second, &[line]);
    // Hidden layers are left out of "all visible", construction lines always.
    a.work.doc.layers[1].visible = false;
    check(&a, &VectorFilter { open: true, closed: true, ..base.clone() }, &[hole, big, plate]);
    a.work.doc.vectors.iter_mut().find(|v| v.id() == big).unwrap().construction = true;
    check(&a, &VectorFilter { open: true, closed: true, ..base }, &[hole, plate]);
}
