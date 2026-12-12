//! Tests that toolpaths worked out side by side are the same as one after another.

use super::*;
use crate::project::Prim;
use toolpath::OpKind;

/// Invented shapes, each with its own toolpath: round profiles and rectangle pockets.
fn many_toolpaths() -> App {
    let mut a = App::for_tests();
    a.new_file();
    a.confirm_job();
    for k in 0..8 {
        let (x, y) = (1.5 + (k % 4) as f64 * 2.6, 2.0 + (k / 4) as f64 * 4.0);
        let prim = if k % 2 == 0 { Prim::Circle { c: [x, y], r: 1.0 } } else { Prim::Rect { c: [x, y], w: 2.0, h: 3.0, corner: 0.2 } };
        let id = a.work.doc.add_vector(prim.paths(), prim);
        a.work.selection.shapes = vec![id];
        a.start_op(if k % 2 == 0 { OpKind::Profile } else { OpKind::Pocket });
        a.calculate_op();
    }
    a
}

#[test]
fn toolpaths_worked_out_side_by_side_are_the_same_as_one_after_another() {
    let mut a = many_toolpaths();
    assert_eq!(a.work.doc.toolpaths.len(), 8);
    let before: Vec<Vec<Move>> = a.work.doc.toolpaths.iter().map(|t| t.moves.to_vec()).collect();
    assert!(before.iter().all(|m| m.iter().any(|m| !m.rapid)));
    for tp in &mut a.work.doc.toolpaths {
        tp.moves = Arc::new(Vec::new());
    }
    a.machining.background_recalc = true;
    a.recalculate_all();
    let started = Instant::now();
    while a.machining.recalc.is_some() {
        assert!(started.elapsed() < Duration::from_secs(120), "never finished");
        a.poll_recalc();
        std::thread::sleep(Duration::from_millis(5));
    }
    let after: Vec<Vec<Move>> = a.work.doc.toolpaths.iter().map(|t| t.moves.to_vec()).collect();
    assert_eq!(before, after, "the same moves, on the same toolpaths");
    assert!(a.work.notices.status.contains("Recalculated 8 toolpath"), "{}", a.work.notices.status);
}
