//! The corner reliefs of jointed pieces, in the Make tab and the box maker: ticked to start with, unticked for sharp
//! corners. And a size below what a model once took, kept as typed with the model saying why it can't be made.

use super::makers::{make_tab_open, open_box_open};
use super::*;

/// The label of the box, in both windows.
const RELIEFS: &str = "Corner reliefs (dog-bones)";

#[test]
fn unticking_the_corner_reliefs_leaves_the_open_box_with_sharp_corners() {
    let mut h = open_box_open();
    let relieved = h.state().shape_windows.makers.preview_points();
    assert!(relieved > 0);
    click(&mut h, RELIEFS);
    h.run();
    let sharp = h.state().shape_windows.makers.preview_points();
    assert!(sharp > 0 && sharp < relieved, "{sharp} points, {relieved} with reliefs");
    click(&mut h, RELIEFS);
    h.run();
    assert_eq!(h.state().shape_windows.makers.preview_points(), relieved, "ticked again, as it was");
}

#[test]
fn the_box_maker_leaves_its_corners_sharp_when_unticked() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    click(&mut h, "Box maker: panels jointed with fingers");
    let reliefs = |h: &Harness<'static, App>| h.state().shape_windows.box_maker.as_ref().map(|f| f.spec.reliefs);
    assert_eq!(reliefs(&h), Some(true));
    click(&mut h, RELIEFS);
    h.run();
    assert_eq!(reliefs(&h), Some(false));
    click(&mut h, "Make the box");
    let a = h.state();
    let square = |p: &crate::geom::Path| {
        let n = p.pts.len();
        (0..n).all(|i| {
            let (a, b) = (p.pts[i], p.pts[(i + 1) % n]);
            (a[0] - b[0]).abs() < 1e-9 || (a[1] - b[1]).abs() < 1e-9
        })
    };
    let panels: Vec<_> = a.work.selection.shapes.iter().filter_map(|id| a.work.doc.vectors.iter().find(|v| v.id() == *id)).collect();
    assert_eq!(panels.len(), 6);
    assert!(panels.iter().all(|v| v.paths.iter().all(square)), "a panel still has a dog-bone");
}

/// A pen holder 60 mm tall, below the 135 it once was held to: kept, said in red, and nothing to place.
#[test]
fn a_pen_holder_lower_than_it_once_took_is_kept_and_says_why() {
    let mut h = make_tab_open();
    click(&mut h, "Storage");
    click(&mut h, "Pen Holder");
    h.state_mut().shape_windows.makers.set_value("height", 60.0);
    h.run();
    assert_eq!(h.state().shape_windows.makers.value("height"), 60.0, "the height is kept as typed");
    assert!(h.state().shape_windows.makers.preview_pieces().is_empty());
    assert!(h.get_by_label("Place on the Sheet").accesskit_node().is_disabled());
}
