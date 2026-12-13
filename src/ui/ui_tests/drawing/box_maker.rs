//! The box maker: its window, and the panels it puts on the sheet.

use super::*;
use crate::geom;
use crate::ui::drawing::box_maker::make_box;

/// A job in millimetres, 600 by 400, 6 thick.
fn board_job() -> App {
    let mut a = new_job();
    a.work.doc.job.units = crate::project::Units::Mm;
    a.work.doc.job.set_width(600.0);
    a.work.doc.job.set_height(400.0);
    a.work.doc.job.set_thickness(6.0);
    a
}

#[test]
fn the_box_maker_puts_six_panels_on_their_own_layer_in_one_step() {
    let mut a = board_job();
    a.shape_windows.open_box_maker(&a.work.doc);
    let f = a.shape_windows.box_maker.take().unwrap();
    assert_eq!(f.spec.thickness, 6.0);
    assert!(f.spec.finger >= 2.0 * f.spec.cutter);
    make_box(&mut a.work, &f).unwrap();
    assert_eq!(a.work.doc.vectors.len(), 6);
    assert_eq!(a.work.selection.shapes.len(), 6);
    let layer = a.work.doc.vectors[0].layer;
    assert_eq!(a.work.doc.layers[layer].name, "Box");
    assert!(a.work.doc.vectors.iter().all(|v| v.layer == layer && v.paths.len() == 1 && v.paths[0].closed));
    // On the sheet, and none on another.
    for v in a.work.doc.vectors.iter() {
        let (lo, hi) = geom::bbox(&v.paths).unwrap();
        assert!(lo[0] > 0.0 && lo[1] > 0.0 && hi[0] < 600.0 && hi[1] < 400.0, "{lo:?} {hi:?}");
    }
    a.do_undo();
    assert!(a.work.doc.vectors.is_empty());
}

#[test]
fn a_box_that_cant_be_made_says_why_and_makes_nothing() {
    let mut a = board_job();
    a.shape_windows.open_box_maker(&a.work.doc);
    let mut f = a.shape_windows.box_maker.take().unwrap();
    f.spec.size = [10.0, 10.0, 10.0];
    assert!(make_box(&mut a.work, &f).unwrap_err().contains("too small"));
    f.spec.size = [200.0, 150.0, 100.0];
    (f.spec.finger, f.spec.cutter) = (4.0, 6.0);
    assert!(make_box(&mut a.work, &f).unwrap_err().contains("narrower than the cutter"));
    assert!(a.work.doc.vectors.is_empty());
}

#[test]
fn the_box_maker_opens_from_the_draw_tab_and_makes_the_box() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    click(&mut h, "Box maker: panels jointed with fingers");
    assert!(h.state().shape_windows.box_maker.is_some());
    click(&mut h, "Make the box");
    assert!(h.state().shape_windows.box_maker.is_none());
    assert_eq!(h.state().work.doc.vectors.len(), 6);
}
