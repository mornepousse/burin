//! Pieces cut free by an optimised group.

use super::*;

/// The person's report: a piece cut last came loose, its cut ended beside the one before. In an
/// optimised group, a cut that frees a piece ends where the material holds it, though it is further.
#[test]
fn an_optimised_group_ends_each_piece_where_the_material_holds_it() {
    use crate::cam::toolpath::{blank_op, cuts_of, default_tools, generate, JobSize, Machine, Side};
    use crate::geom::{rect, Path};
    let mut h = job_with_square([5.0, 5.0]);
    let doc = &mut h.state_mut().work.doc;
    (doc.job.width, doc.job.height, doc.job.thickness) = (12.0, 10.0, 0.5);
    let made = |name: &str, x: f64| {
        let mut tool = default_tools()[0].clone();
        tool.dia = 0.25;
        let mut op = blank_op(OpKind::Profile, name.into(), tool, 0.5, vec![Path::closed(rect([x, 5.0], 2.0, 2.0, 0.0))]);
        (op.side, op.start_at, op.tabs) = (Side::Outside, StartAt::Optimize, false);
        let moves = generate(&op, Machine::new(0.2, [0.0, 0.0, 0.8], 0.2), &JobSize::new(12.0, 10.0, 0.5), None).unwrap();
        crate::project::Toolpath {
            group: Some("G".into()),
            op,
            visible: true,
            color: [0, 0, 0],
            moves: std::sync::Arc::new(moves),
            kept_moves: None,
            kept_steps: None,
            face: 0,
            sheet: 0,
        }
    };
    doc.toolpaths = vec![made("Left", 2.0), made("Right", 4.8)].into();
    h.state_mut().set_group_optimized("G", true);
    let chosen = h.state().work.doc.toolpaths.clone();
    let refs: Vec<&crate::project::Toolpath> = chosen.iter().collect();
    let out = h.state().optimized_for_output(&refs).unwrap();
    let cuts = cuts_of(&out[0].moves, 0);
    let last = cuts[cuts.len() - 1].moves.last().unwrap().p;
    assert!(last[0] > 5.0, "the second piece ends at {last:?}, beside the first");
}
