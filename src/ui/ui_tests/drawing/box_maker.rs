//! The box maker: its window, and the panels it puts on the sheet.

use super::*;
use crate::geom;
use crate::ui::drawing::box_maker::make_box;
use crate::ui::ui_tests::drawing::makers::on_layer;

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
fn the_box_maker_puts_six_panels_on_the_outlines_layer_in_one_step() {
    let mut a = board_job();
    a.shape_windows.open_box_maker(&a.work.doc);
    let mut f = a.shape_windows.box_maker.take().unwrap();
    assert_eq!(f.spec.thickness, 6.0);
    // Fingers about three boards wide, and odd: (200 - 12) / 18 is about 10, so 11; (150 - 12) / 18 about 8, so 9.
    assert_eq!(f.spec.fingers, [11, 9, 5]);
    f.labels = false;
    make_box(&mut a.work, &f).unwrap();
    assert_eq!(a.work.doc.vectors.len(), 6);
    assert_eq!(a.work.selection.shapes.len(), 6);
    let layer = a.work.doc.vectors[0].layer;
    assert_eq!(a.work.doc.layers[layer].name, "Box: Outlines");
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
    (f.spec.fingers, f.spec.cutter) = ([41, 31, 21], 6.0);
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
    // Each panel and its name, a piece called by it; the panels alone chosen, for their toolpath.
    let a = h.state();
    assert_eq!(a.work.doc.vectors.len(), 12);
    assert_eq!(a.work.selection.shapes.len(), 6);
    let names: Vec<String> = a.work.doc.pieces().rows().into_iter().map(|r| r.name).collect();
    assert_eq!(names, ["Bottom", "Top", "Front", "Back", "Left", "Right"]);
    for row in a.work.doc.pieces().rows() {
        let [panel, text] = [0, 1].map(|k| a.work.doc.vectors.iter().find(|v| v.id() == row.shapes[k]).unwrap());
        let ((plo, phi), (tlo, thi)) = (geom::bbox(&panel.paths).unwrap(), geom::bbox(&text.paths).unwrap());
        assert!(tlo[0] > plo[0] && tlo[1] > plo[1] && thi[0] < phi[0] && thi[1] < phi[1], "{} inside its panel", row.name);
    }
}

/// Made from the window: no toolpath, no toolpath form; the panels on the outlines layer and their names on theirs,
/// all taken back by one undo, layers too.
#[test]
fn the_box_makes_no_toolpath_and_puts_each_kind_of_shape_on_its_layer() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let layers = h.state().work.doc.layers.len();
    click(&mut h, "Box maker: panels jointed with fingers");
    assert!(h.query_by_label("Then open a profile toolpath that cuts them out").is_none());
    click(&mut h, "Make the box");
    let a = h.state_mut();
    assert!(a.work.doc.toolpaths.is_empty());
    assert!(!matches!(a.machining.right, RightMode::Op { .. }), "no toolpath form opened");
    assert_eq!((on_layer(a, "Box: Outlines"), on_layer(a, "Box: Names")), (6, 6));
    assert!(a.work.notices.status.contains("make their toolpaths"), "{}", a.work.notices.status);
    a.do_undo();
    assert!(a.work.doc.vectors.is_empty() && a.work.doc.layers.len() == layers);
}

/// A box with its lid set on: seven panels, the lid and its plug named for what they are.
#[test]
fn a_set_on_lid_comes_with_its_plug() {
    let mut a = board_job();
    a.shape_windows.open_box_maker(&a.work.doc);
    let mut f = a.shape_windows.box_maker.take().unwrap();
    f.spec.lid = crate::boxes::Lid::SetOn;
    make_box(&mut a.work, &f).unwrap();
    let names: Vec<String> = a.work.doc.pieces().rows().into_iter().map(|r| r.name).collect();
    assert_eq!(names, ["Bottom", "Front", "Back", "Left", "Right", "Lid", "Lid plug"]);
}

/// A box with a lid that slips over: ten panels, those of the lid named for it.
#[test]
fn a_slip_on_lid_has_its_own_named_panels() {
    let mut a = board_job();
    a.shape_windows.open_box_maker(&a.work.doc);
    let mut f = a.shape_windows.box_maker.take().unwrap();
    f.spec.lid = crate::boxes::Lid::SlipOn;
    make_box(&mut a.work, &f).unwrap();
    let names: Vec<String> = a.work.doc.pieces().rows().into_iter().map(|r| r.name).collect();
    assert_eq!(names, ["Bottom", "Front", "Back", "Left", "Right", "Lid", "Lid front", "Lid back", "Lid left", "Lid right"]);
}

/// With dividers: they come as panels of their own, named, and the slots that hold them are cut through
/// the bottom and the walls, in the same shape as the panel's outline, so one profile cuts both.
#[test]
fn dividers_come_with_the_slots_that_hold_them() {
    let mut a = board_job();
    a.work.doc.job.set_width(900.0);
    a.shape_windows.open_box_maker(&a.work.doc);
    let mut f = a.shape_windows.box_maker.take().unwrap();
    (f.spec.dividers, f.spec.cutter) = ([1, 1], 3.0);
    make_box(&mut a.work, &f).unwrap();
    let rows = a.work.doc.pieces().rows();
    let names: Vec<&str> = rows.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names[6..], ["Divider, front to back", "Divider, side to side"]);
    let bottom = a.work.doc.vectors.iter().find(|v| v.id() == rows[0].shapes[0]).unwrap();
    assert!(bottom.paths.len() > 1 && bottom.paths.iter().all(|p| p.closed));
}

/// Screw holes narrower than the cutter: a circle each, in its panel's piece, on a layer of their diameter to drill.
#[test]
fn small_screw_holes_go_on_a_layer_of_their_own_to_drill() {
    let mut a = board_job();
    a.shape_windows.open_box_maker(&a.work.doc);
    let mut f = a.shape_windows.box_maker.take().unwrap();
    (f.spec.cutter, f.spec.screws) = (6.0, Some(3.0));
    make_box(&mut a.work, &f).unwrap();
    assert_eq!(a.work.selection.shapes.len(), 6, "the panels are chosen");
    let holes: Vec<u64> = a
        .work
        .doc
        .vectors
        .iter()
        .filter(|v| matches!(v.prim(), crate::project::Prim::Circle { r, .. } if *r == 1.5))
        .map(|v| v.id())
        .collect();
    // Every finger of every edge: four edges of 11, of 9 and of 5.
    assert_eq!(holes.len(), 4 * 11 + 4 * 9 + 4 * 5);
    assert_eq!(on_layer(&a, "Box: Holes 3.0 mm"), holes.len());
    let rows = a.work.doc.pieces().rows();
    assert!(holes.iter().all(|h| rows.iter().any(|r| r.shapes.contains(h))), "each hole moves with its panel");
    assert!(a.work.doc.toolpaths.is_empty());
}

/// Screw holes wider than the cutter are cut from inside by the panels' profile: they are part of
/// each panel's shape, on the outlines layer.
#[test]
fn wide_screw_holes_are_cut_with_the_profile() {
    let mut a = board_job();
    a.shape_windows.open_box_maker(&a.work.doc);
    let mut f = a.shape_windows.box_maker.take().unwrap();
    (f.spec.cutter, f.spec.screws) = (3.0, Some(5.0));
    make_box(&mut a.work, &f).unwrap();
    assert!(a.work.doc.toolpaths.is_empty());
    // Bottom, top, then the front.
    let front = a.work.doc.vectors.iter().find(|v| v.id() == a.work.selection.shapes[2]).unwrap();
    assert_eq!(front.paths.len(), 1 + 6 + 6 + 3 + 3);
}

/// With handles, the left and right panels each have their hand hole in the same shape as their
/// outline, so the profile cuts it out from inside.
#[test]
fn handles_are_cut_out_of_the_sides() {
    let mut a = board_job();
    a.shape_windows.open_box_maker(&a.work.doc);
    let mut f = a.shape_windows.box_maker.take().unwrap();
    (f.spec.handles, f.spec.cutter) = (Some(f.handle), 6.0);
    make_box(&mut a.work, &f).unwrap();
    let rows = a.work.doc.pieces().rows();
    let paths = |name: &str| {
        let row = rows.iter().find(|r| r.name == name).unwrap();
        a.work.doc.vectors.iter().find(|v| v.id() == row.shapes[0]).unwrap().paths.len()
    };
    assert_eq!((paths("Left"), paths("Right"), paths("Front"), paths("Bottom")), (2, 2, 1, 1));
}

/// Bolts and nuts of a metric size: the holes take the bolt's clearance, and every gap gets the
/// T-shaped slot of the nut, in the panel's own outline, so the profile cuts it.
#[test]
fn bolts_put_t_slots_for_their_nuts_in_the_outlines() {
    let mut a = board_job();
    a.shape_windows.open_box_maker(&a.work.doc);
    let mut f = a.shape_windows.box_maker.take().unwrap();
    f.spec.cutter = 3.0;
    make_box(&mut a.work, &f).unwrap();
    let plain = a.work.doc.vectors[0].paths[0].pts.len();
    a.do_undo();
    // M5: a 5.5 hole, wider than the cutter, so cut with the profile.
    f.take_bolts(2, 1.0);
    assert_eq!(f.spec.screws, Some(5.5));
    let nut = f.spec.nuts.unwrap();
    assert_eq!((nut.width, nut.thickness, nut.length), (8.0, 4.0, f.bolt_length));
    make_box(&mut a.work, &f).unwrap();
    assert!(a.work.doc.toolpaths.is_empty());
    let bottom = &a.work.doc.vectors[0];
    assert!(bottom.paths[0].pts.len() > plain + 12 * 16, "{} {plain}", bottom.paths[0].pts.len());
}

/// A sliding lid: the lid comes as a panel of its own, and the grooves in the back and the sides as
/// rectangles in their pieces, on a layer that says they are pocketed halfway into the board.
#[test]
fn a_sliding_lid_comes_with_its_grooves_on_a_pocket_layer() {
    let mut a = board_job();
    a.shape_windows.open_box_maker(&a.work.doc);
    let mut f = a.shape_windows.box_maker.take().unwrap();
    (f.spec.lid, f.spec.cutter) = (crate::boxes::Lid::Sliding, 3.0);
    make_box(&mut a.work, &f).unwrap();
    let names: Vec<String> = a.work.doc.pieces().rows().into_iter().map(|r| r.name).collect();
    assert_eq!(names, ["Bottom", "Front", "Back", "Left", "Right", "Sliding lid"]);
    assert_eq!(on_layer(&a, "Box: Pockets 3.0 mm"), 3);
    assert!(a.work.doc.toolpaths.is_empty());
    assert_eq!(a.work.selection.shapes.len(), 6, "the panels");
}

/// Through tenons: the bottom is a plate reaching past the walls, its mortises in its own shape, so
/// the profile cuts them from inside.
#[test]
fn through_tenons_make_a_bottom_with_mortises() {
    let mut a = board_job();
    a.shape_windows.open_box_maker(&a.work.doc);
    let mut f = a.shape_windows.box_maker.take().unwrap();
    (f.spec.tenons, f.spec.cutter, f.spec.lid) = (Some(f.overhang), 3.0, crate::boxes::Lid::Open);
    make_box(&mut a.work, &f).unwrap();
    let bottom = a.work.doc.vectors.iter().find(|v| v.id() == a.work.selection.shapes[0]).unwrap();
    // Around and mortises: 2 x 5 under the front and back (11 fingers), 2 x 4 under the sides (9).
    assert_eq!(bottom.paths.len(), 1 + 2 * 5 + 2 * 4);
    let (lo, hi) = geom::bbox(&bottom.paths[..1]).unwrap();
    assert!(((hi[0] - lo[0]) - 212.0).abs() < 1e-6 && ((hi[1] - lo[1]) - 162.0).abs() < 1e-6);
}

/// A mitred box: five panels, the lines a 90° V-bit follows a board deep to cut the walls' edges at 45° on a layer of
/// their own, and the bottom's groove on its pocket layer; no toolpath.
#[test]
fn a_mitred_box_puts_its_mitre_lines_on_a_layer_of_their_own() {
    let mut a = board_job();
    a.shape_windows.open_box_maker(&a.work.doc);
    let mut f = a.shape_windows.box_maker.take().unwrap();
    (f.spec.mitred, f.spec.lid, f.spec.cutter, f.labels) = (true, crate::boxes::Lid::Open, 3.0, false);
    make_box(&mut a.work, &f).unwrap();
    assert_eq!(a.work.selection.shapes.len(), 5);
    assert!(a.work.doc.toolpaths.is_empty());
    assert!(on_layer(&a, "Box: Mitre lines") >= 8, "{}", on_layer(&a, "Box: Mitre lines"));
    assert!(on_layer(&a, "Box: Pockets 3.0 mm") >= 1, "the bottom's groove");
    assert!(a.work.notices.status.contains("90° V-bit"), "{}", a.work.notices.status);
    // No V-bit line comes nearer a board's thickness to another panel than its own.
    let outlines: Vec<_> = a.work.selection.shapes.iter().map(|id| a.work.doc.vectors.iter().find(|v| v.id() == *id).unwrap()).collect();
    for (i, v) in outlines.iter().enumerate() {
        let (lo, hi) = geom::bbox(&v.paths).unwrap();
        for w in &outlines[i + 1..] {
            let (lo2, hi2) = geom::bbox(&w.paths).unwrap();
            let apart = (lo2[0] - hi[0]).max(lo[0] - hi2[0]).max(lo2[1] - hi[1]).max(lo[1] - hi2[1]);
            assert!(apart >= 6.0, "{apart}");
        }
    }
}
