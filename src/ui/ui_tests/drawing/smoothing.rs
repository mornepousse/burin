//! Short straight lines made arcs and curves again: whole shapes, and part of one with the node tool.

use super::*;
use crate::geom::Path;

/// A 6 by 4 plate, its corners rounded, each rounding drawn as six sides.
fn plate() -> Vec<[f64; 2]> {
    [([7.0, 4.0], -90.0), ([7.0, 6.0], 0.0), ([3.0, 6.0], 90.0), ([3.0, 4.0], 180.0)]
        .into_iter()
        .flat_map(|(c, start): ([f64; 2], f64)| {
            (0..=6).map(move |k| {
                let a = (start + 15.0 * k as f64).to_radians();
                [c[0] + a.cos(), c[1] + a.sin()]
            })
        })
        .collect()
}

fn job_with_plate() -> (Harness<'static, App>, u64) {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().drawing.view2d.snap = false;
    let id = h.state_mut().work.doc.add_vector(vec![Path::closed(plate())], Prim::Free);
    h.state_mut().work.selection.shapes = vec![id];
    h.run();
    (h, id)
}

fn anchors(h: &Harness<'static, App>) -> Vec<crate::bezier::Anchor> {
    match &h.state().work.doc.vectors[0].prim() {
        Prim::Bezier { anchors, .. } => anchors.clone(),
        other => panic!("a curve, not {other:?}"),
    }
}

#[test]
fn the_window_smooths_the_chosen_shape_in_its_place() {
    let (mut h, id) = job_with_plate();
    click(&mut h, "Smooth Shapes");
    assert!(h.query_by_label_contains("28 points before, 12 now.").is_some());
    click(&mut h, "Apply");
    assert_eq!(h.state().work.doc.vectors.len(), 1);
    assert_eq!((h.state().work.doc.vectors[0].id(), h.state().work.selection.shapes.clone()), (id, vec![id]), "the same shape");
    assert_eq!(anchors(&h).len(), 12);
    let round = anchors(&h).iter().filter(|a| ((a.at[0] - 7.0).hypot(a.at[1] - 6.0) - 1.0).abs() < 1e-6).count();
    assert_eq!(round, 3, "the corner's two ends and middle are on its circle");
    click(&mut h, "Undo");
    assert_eq!(h.state().work.doc.vectors[0].paths[0].pts, plate());
}

#[test]
fn separate_lines_are_joined_and_smoothed_and_stay_in_their_toolpath() {
    let (mut h, _) = job_with_plate();
    let pts = plate();
    let n = pts.len();
    let layer = a_layer_and_a_toolpath(&mut h);
    h.state_mut().work.doc.vectors.clear();
    // Every side a line of its own, some drawn the other way, as drawings come in.
    let ids: Vec<u64> = (0..n)
        .map(|k| {
            let (a, b) = (pts[k], pts[(k + 1) % n]);
            let id = h.state_mut().work.doc.add_vector(vec![Path::open(if k % 3 == 0 { vec![b, a] } else { vec![a, b] })], Prim::Free);
            h.state_mut().work.doc.vectors.last_mut().unwrap().layer = layer;
            id
        })
        .collect();
    h.state_mut().work.doc.toolpaths[0].op.source = ids.clone();
    h.state_mut().work.selection.shapes = ids.clone();
    h.state_mut().open_curve_fit();
    h.run();
    click(&mut h, "Apply");
    let doc = &h.state().work.doc;
    assert_eq!(doc.vectors.len(), 1);
    assert!(doc.vectors[0].paths[0].closed && doc.vectors[0].layer == layer);
    assert_eq!(doc.toolpaths[0].op.source, [doc.vectors[0].id()]);
    assert_eq!(anchors(&h).len(), 12);
}

#[test]
fn a_group_keeps_its_shapes_each_smoothed() {
    let (mut h, id) = job_with_plate();
    let other = h.state_mut().work.doc.add_vector(vec![Path::closed(crate::geom::rect([5.0, 5.0], 1.0, 1.0, 0.0))], Prim::Free);
    h.state_mut().work.selection.shapes = vec![id, other];
    h.state_mut().group_selected();
    let group = h.state().work.selection.shapes[0];
    h.state_mut().open_curve_fit();
    h.run();
    click(&mut h, "Apply");
    let v = &h.state().work.doc.vectors[0];
    assert!(v.id() == group && v.members.len() == 2 && v.paths.len() == 2);
    assert!(matches!(v.members[0].prim(), Prim::Bezier { anchors, .. } if anchors.len() == 12));
    assert_eq!(v.members[1].paths[0].pts.len(), 4, "the square is left alone");
    assert!(v.members_now().is_some(), "can be ungrouped");
}

#[test]
fn shapes_drawn_as_what_they_are_stay() {
    let (mut h, _) = job_with_shape(Prim::Circle { c: [5.0, 5.0], r: 2.0 });
    h.state_mut().open_curve_fit();
    h.run();
    assert!(h.query_by_label_contains("Nothing to smooth").is_some());
    assert!(matches!(h.state().work.doc.vectors[0].prim(), Prim::Circle { .. }));
}

/// The person's request: part of a shape only, the rest left as it was.
#[test]
fn part_of_a_line_is_made_an_arc_with_the_node_tool() {
    let (mut h, id) = job_with_plate();
    h.state_mut().drawing.in_hand.tool = crate::ui::app::Tool2::Nodes;
    h.run();
    let pts = plate();
    // The two ends of the top right rounding clicked, the second with Shift.
    let (a, b) = (h.state().drawing.view2d.camera.to_screen(pts[7]), h.state().drawing.view2d.camera.to_screen(pts[13]));
    click_at(&mut h, a);
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::SHIFT));
    h.run();
    click_at(&mut h, b);
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    h.run();
    assert_eq!(h.state().work.selection.picked_nodes, [(id, 7), (id, 13)]);
    click(&mut h, "Turn this part into an arc");
    let now = anchors(&h);
    assert_eq!(now.len(), 28 - 5 + 1);
    for k in (0..7).chain(14..28) {
        assert!(now.iter().any(|x| *x == crate::bezier::Anchor::corner(pts[k])), "point {k} as it was");
    }
    assert!(h.state().work.notices.status.contains("Arc of radius 1.0 "), "{}", h.state().work.notices.status);
    click(&mut h, "Undo");
    assert!(
        matches!(h.state().work.doc.vectors[0].prim(), Prim::Free) && h.state().work.doc.vectors[0].paths[0].pts == pts,
        "one step back"
    );
}

#[test]
fn part_of_a_line_is_smoothed_from_the_right_click_menu() {
    let (mut h, _) = job_with_plate();
    h.state_mut().drawing.in_hand.tool = crate::ui::app::Tool2::Nodes;
    h.run();
    // A box around the top right rounding picks its points.
    let (a, b) = (h.state().drawing.view2d.camera.to_screen([6.8, 7.3]), h.state().drawing.view2d.camera.to_screen([8.3, 5.8]));
    drag(&mut h, a, b);
    assert_eq!(h.state().work.selection.picked_nodes.len(), 7, "{:?}", h.state().work.selection.picked_nodes);
    let at = h.state().drawing.view2d.camera.to_screen([8.0, 6.0]);
    h.hover_at(at);
    h.run();
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed, modifiers: Default::default() });
        h.run();
    }
    // The panel has the same button: the menu's row is the last one.
    h.get_all_by_label("Smooth this part").last().unwrap().click();
    h.run();
    assert_eq!(anchors(&h).len(), 24);
}

/// Plain lines are edited by their points as curves are, without becoming curves.
#[test]
fn the_points_of_a_plain_line_are_picked_moved_and_taken_away() {
    let (mut h, id) = job_with_plate();
    h.state_mut().drawing.in_hand.tool = crate::ui::app::Tool2::Nodes;
    h.state_mut().work.selection.picked_nodes = vec![(id, 8), (id, 9)];
    h.run();
    let before = plate();
    h.key_press(egui::Key::ArrowRight);
    h.run();
    let moved = h.state().work.doc.vectors[0].paths[0].pts.clone();
    assert!((0..28).all(|k| (moved[k] != before[k]) == (k == 8 || k == 9)));
    h.key_press(egui::Key::Delete);
    h.run();
    let left = &h.state().work.doc.vectors[0];
    assert_eq!(left.paths[0].pts.len(), 26);
    assert!(matches!(left.prim(), Prim::Free));
}
