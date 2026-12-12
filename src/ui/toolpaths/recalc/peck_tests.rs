//! Tests of the simulation of a drilled hole.

use super::*;
use crate::project::Prim;
use toolpath::OpKind;

/// Step by step, the simulation shows a pecked hole as the tool goes down a little, comes up,
/// and goes down further: each peck is a step of its own.
#[test]
fn the_simulation_steps_through_each_peck_of_a_drilled_hole() {
    let mut a = App::for_tests();
    a.new_file();
    a.confirm_job();
    let hole = Prim::Circle { c: [3.0, 3.0], r: 0.125 };
    let id = a.work.doc.add_vector(hole.paths(), hole);
    a.work.selection.shapes = vec![id];
    a.start_op(OpKind::Drill);
    if let RightMode::Op { op, .. } = &mut a.machining.right {
        op.peck = true;
        op.tool.pass_depth = op.cut_depth / 4.0;
    }
    a.calculate_op();
    assert_eq!(a.work.doc.toolpaths.len(), 1);
    a.preview(vec![0]);
    a.model3d.view.carve.anim.playing = false;
    let mut heights = Vec::new();
    while a.advance_preview(1) {
        if let Some((p, _)) = a.model3d.view.carve.anim.tool_at {
            heights.push(p[2]);
        }
    }
    // Down, up, further down, ...: the deepest so far grows four times, with lifts between.
    let mut deeper = 0;
    let mut deepest = 0.0f64;
    let mut lifts = 0;
    for w in heights.windows(2) {
        if w[1] < deepest - 1e-9 {
            deeper += 1;
            deepest = w[1];
        }
        if w[1] > w[0] + 1e-9 && w[0] < 0.0 {
            lifts += 1;
        }
    }
    assert!(deeper >= 4, "four pecks, each further down: {heights:?}");
    assert!(lifts >= 3, "out of the hole between them: {heights:?}");
}
