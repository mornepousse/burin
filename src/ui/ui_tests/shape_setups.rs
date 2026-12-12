//! Jobs with shapes drawn, set up for the drawing tests, and what they measure.

use super::*;

/// Lines that cross one tall line, ready to be trimmed from the Trim form.
pub(in crate::ui::ui_tests) fn trim_setup() -> Harness<'static, App> {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let line = |p: [f64; 2], q: [f64; 2]| crate::geom::Path::open(vec![p, q]);
    for y in [3.0, 5.0, 7.0] {
        h.state_mut().work.doc.add_vector(vec![line([1.0, y], [9.0, y])], Prim::Free);
    }
    h.state_mut().work.doc.add_vector(vec![line([5.0, 1.0], [5.0, 9.0])], Prim::Free);
    h.run();
    click(&mut h, "Trim lines");
    h
}

pub(in crate::ui::ui_tests) fn right_ends(h: &Harness<'static, App>) -> Vec<f64> {
    h.state().work.doc.vectors[..3].iter().map(|v| v.paths.iter().flat_map(|p| p.pts.iter().map(|q| q[0])).fold(0.0, f64::max)).collect()
}

/// A started job with one square, nothing else open.
pub(in crate::ui::ui_tests) fn job_with_square(at: [f64; 2]) -> Harness<'static, App> {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let id = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect(at, 2.0, 2.0, 0.0))], Prim::Free);
    h.state_mut().work.selection.shapes = vec![id];
    h.run();
    h
}

/// A 2 by 2 square at the middle of the job, and a long line above it.
pub(in crate::ui::ui_tests) fn box_setup() -> (Harness<'static, App>, u64, u64) {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().drawing.view2d.snap = false;
    h.state_mut().work.selection.shapes.clear();
    let square = h.state().work.doc.vectors[0].id();
    let line = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::open(vec![[1.0, 8.0], [9.0, 8.0]])], Prim::Free);
    h.run();
    (h, square, line)
}

pub(in crate::ui::ui_tests) fn box_drag(h: &mut Harness<'static, App>, from: [f64; 2], to: [f64; 2]) {
    let (a, b) = (h.state().drawing.view2d.camera.to_screen(from), h.state().drawing.view2d.camera.to_screen(to));
    drag(h, a, b);
}

/// A started job with one shape selected.
pub(in crate::ui::ui_tests) fn job_with_shape(prim: Prim) -> (Harness<'static, App>, u64) {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let id = h.state_mut().work.doc.add_vector(prim.paths(), prim);
    h.state_mut().work.selection.shapes = vec![id];
    h.run();
    (h, id)
}

/// A job with a 4 by 2 rectangle, nothing selected.
pub(in crate::ui::ui_tests) fn sketch_rect() -> (Harness<'static, App>, u64) {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().drawing.view2d.snap = false;
    h.state_mut().drawing.view2d.snap_shapes = false;
    let prim = Prim::Rect { c: [5.0, 5.0], w: 4.0, h: 2.0, corner: 0.0 };
    let id = h.state_mut().work.doc.add_vector(prim.paths(), prim);
    h.run();
    (h, id)
}

pub(in crate::ui::ui_tests) fn is_square(a: &App, id: u64) -> bool {
    let v = a.work.doc.vectors.iter().find(|v| v.id() == id).unwrap();
    crate::geom::is_rectangle(&v.paths[0])
}

/// Three shapes: a part's outline and hole in a piece, and something beside them.
pub(in crate::ui::ui_tests) fn sheet_with_a_piece() -> (Harness<'static, App>, u64, u64, u64) {
    let mut h = job_with_square([3.0, 3.0]);
    let outline = h.state().work.doc.vectors[0].id();
    let c = [3.0, 3.0];
    let hole =
        h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle(c, 0.25))], Prim::Circle { c, r: 0.25 });
    let c = [8.0, 8.0];
    let beside =
        h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle(c, 0.25))], Prim::Circle { c, r: 0.25 });
    h.state_mut().work.selection.shapes = vec![outline, hole];
    h.run();
    click(&mut h, "Make Piece");
    (h, outline, hole, beside)
}

pub(in crate::ui::ui_tests) fn left_of(h: &Harness<'static, App>, id: u64) -> f64 {
    crate::geom::bbox(&h.state().work.doc.vectors.iter().find(|v| v.id() == id).unwrap().paths).unwrap().0[0]
}

pub(in crate::ui::ui_tests) fn box_of(h: &Harness<'static, App>, id: u64) -> ([f64; 2], [f64; 2]) {
    crate::geom::bbox(&h.state().work.doc.vectors.iter().find(|v| v.id() == id).unwrap().paths).unwrap()
}

/// A sheet with the piece, its hole drilled and its outline cut.
pub(in crate::ui::ui_tests) fn cut_piece() -> (Harness<'static, App>, u64, u64, u64) {
    let (mut h, outline, hole, beside) = sheet_with_a_piece();
    h.state_mut().work.selection.shapes = vec![hole];
    h.state_mut().start_op(toolpath::OpKind::Drill);
    h.state_mut().calculate_op();
    h.state_mut().work.selection.shapes = vec![outline];
    h.state_mut().start_op(toolpath::OpKind::Profile);
    h.state_mut().calculate_op();
    h.state_mut().machining.right = RightMode::List;
    h.state_mut().layout.view3d = false;
    h.state_mut().work.selection.shapes.clear();
    h.run();
    (h, outline, hole, beside)
}
