//! Butterfly keys: pockets across a joint, the keys beside the sheet, and the pockets machined.

use super::*;
use crate::geom;
use crate::ui::drawing::keys::make_keys;

/// A job in millimetres, 600 by 400, 20 thick, with the line where two boards meet chosen.
fn joint_job() -> App {
    let mut a = new_job();
    a.work.doc.job.units = crate::project::Units::Mm;
    a.work.doc.job.set_width(600.0);
    a.work.doc.job.set_height(400.0);
    a.work.doc.job.set_thickness(20.0);
    let line = vec![geom::Path::open(vec![[100.0, 200.0], [500.0, 200.0]])];
    let id = a.work.doc.add_vector(line, crate::project::Prim::Free);
    a.work.selection.shapes = vec![id];
    a
}

#[test]
fn keys_cross_the_joint_and_their_pockets_are_machined() {
    let mut a = joint_job();
    a.shape_windows.open_keys(&mut a.work);
    let f = a.shape_windows.keys.take().unwrap();
    // 400 long, keys 60 long: about one every 240, so 2; half the board deep.
    assert_eq!((f.count, f.depth), (2, 10.0));
    make_keys(&mut a.work, &f).unwrap();
    // The line, then a pocket and a key for each.
    assert_eq!(a.work.doc.vectors.len(), 1 + 2 * 2);
    let pockets = a.work.selection.shapes.clone();
    assert_eq!(pockets.len(), 2);
    for id in &pockets {
        let v = a.work.doc.vectors.iter().find(|v| v.id() == *id).unwrap();
        let (lo, hi) = geom::bbox(&v.paths).unwrap();
        // Across the joint at y 200: 60 long across it, a little under 30 along it.
        assert!((hi[1] - lo[1] - 60.0).abs() < 1e-6 && ((lo[1] + hi[1]) / 2.0 - 200.0).abs() < 1e-6, "{lo:?} {hi:?}");
        assert!(hi[0] - lo[0] < 30.0 && hi[0] - lo[0] > 27.0);
    }
    // The keys beside the sheet, past its right edge.
    let keys: Vec<_> = a.work.doc.vectors.iter().skip(1).filter(|v| !pockets.contains(&v.id())).collect();
    assert_eq!(keys.len(), 2);
    assert!(keys.iter().all(|v| geom::bbox(&v.paths).unwrap().0[0] > 600.0));
    // One pocket toolpath, worked out.
    assert_eq!(a.work.doc.toolpaths.len(), 1);
    let pocket = &a.work.doc.toolpaths[0];
    assert_eq!(pocket.op.kind, crate::cam::toolpath::OpKind::Pocket);
    assert_eq!(pocket.op.cut_depth, 10.0);
    assert!(!pocket.moves().is_empty());
    a.do_undo();
    assert_eq!(a.work.doc.vectors.len(), 1);
}

#[test]
fn keys_need_a_line_and_a_waist() {
    let mut a = new_job();
    a.shape_windows.open_keys(&mut a.work);
    assert!(a.shape_windows.keys.is_none());
    let mut a = joint_job();
    a.shape_windows.open_keys(&mut a.work);
    let mut f = a.shape_windows.keys.take().unwrap();
    f.key.waist = f.key.width;
    assert!(make_keys(&mut a.work, &f).is_err());
    assert_eq!(a.work.doc.vectors.len(), 1);
}
