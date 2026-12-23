//! The points of a shape, edited with the node tool.

use super::*;

#[test]
fn a_value_typed_while_dragging_a_point_places_it() {
    let mut h = job_with_square([3.0, 3.0]);
    let id = h.state().work.doc.vectors[0].id();
    h.state_mut().work.selection.shapes = vec![id];
    h.state_mut().drawing.in_hand.tool = crate::ui::app::Tool2::Nodes;
    h.run();
    let point = |h: &Harness<'static, App>| h.state().work.doc.vectors[0].paths[0].pts[0];
    let start = point(&h);
    // Dragged a little up so far: 0.75 puts it exactly that far up from where it was.
    h.state_mut().work.doc.vectors[0].paths[0].pts[0] = [start[0], start[1] + 0.2];
    h.state_mut().drawing.view2d.drag = Drag::Node { id, path: 0, index: 0, start, lined_up: [None, None] };
    h.input_mut().events.push(egui::Event::Text("0.75".into()));
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    let now = point(&h);
    assert!((now[0] - start[0]).abs() < 1e-9 && (now[1] - start[1] - 0.75).abs() < 1e-9, "{start:?} {now:?}");
    assert!(matches!(h.state().drawing.view2d.drag, Drag::None));
    // Two values: by that much each way from where it was.
    let start = point(&h);
    h.state_mut().drawing.view2d.drag = Drag::Node { id, path: 0, index: 0, start, lined_up: [None, None] };
    h.input_mut().events.push(egui::Event::Text("-1,0.5".into()));
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    let now = point(&h);
    assert!((now[0] - start[0] + 1.0).abs() < 1e-9 && (now[1] - start[1] - 0.5).abs() < 1e-9, "{start:?} {now:?}");
}

/// The person's request: the pencil's lines have anchors with handles, which the node tool moves.
#[test]
fn curve_anchors_and_handles_are_edited_with_the_node_tool() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().drawing.view2d.snap = false;
    let anchors = crate::bezier::through(&[[2.0, 2.0], [4.0, 4.0], [6.0, 2.0]], false);
    let prim = Prim::Bezier { anchors, closed: false };
    let id = h.state_mut().work.doc.add_vector(prim.paths(), prim);
    h.state_mut().work.selection.shapes = vec![id];
    h.state_mut().drawing.in_hand.tool = crate::ui::app::Tool2::Nodes;
    h.run();
    let curve = |h: &Harness<'static, App>| match &h.state().work.doc.vectors[0].prim() {
        Prim::Bezier { anchors, .. } => anchors.clone(),
        _ => panic!("still a curve"),
    };
    // The middle anchor dragged up: its handles come with it, and the line follows.
    let before = curve(&h)[1];
    let from = h.state().drawing.view2d.camera.to_screen([4.0, 4.0]);
    let to = h.state().drawing.view2d.camera.to_screen([4.0, 5.0]);
    drag(&mut h, from, to);
    let a = curve(&h)[1];
    assert!((a.at[1] - 5.0).abs() < 0.05 && (a.on[1] - before.on[1] - 1.0).abs() < 0.05, "{a:?}");
    let top = h.state().work.doc.vectors[0].paths[0].pts.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
    assert!((top - 5.0).abs() < 0.05, "{top}");
    // Its handle turned: the other one turns too, staying in line.
    let from = h.state().drawing.view2d.camera.to_screen(a.on);
    let to = h.state().drawing.view2d.camera.to_screen([a.on[0], a.on[1] + 0.6]);
    drag(&mut h, from, to);
    let b = curve(&h)[1];
    let (u, w) = ([b.at[0] - b.back[0], b.at[1] - b.back[1]], [b.on[0] - b.at[0], b.on[1] - b.at[1]]);
    assert!((u[0] * w[1] - u[1] * w[0]).abs() < 1e-6, "smooth: in line {b:?}");
    assert!(b.on[1] > a.on[1] + 0.3);
    // A double click makes it a corner.
    let at = h.state().drawing.view2d.camera.to_screen(b.at);
    h.ctx.options_mut(|o| o.input_options.max_double_click_delay = 3.0);
    for _ in 0..20 {
        h.step();
    }
    click_at(&mut h, at);
    click_at(&mut h, at);
    assert!(!curve(&h)[1].smooth, "a corner now");
}

/// The person's request: the node tool shows what kind each point is, and changes it, as in other
/// drawing programs; the node tool and the pencil each have a button to leave them.
#[test]
fn the_node_panel_shows_and_changes_the_kind_of_point_and_closes() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().drawing.view2d.snap = false;
    let anchors = crate::bezier::through(&[[2.0, 2.0], [4.0, 4.0], [6.0, 2.0], [8.0, 4.0]], false);
    let prim = Prim::Bezier { anchors, closed: false };
    let id = h.state_mut().work.doc.add_vector(prim.paths(), prim);
    h.state_mut().work.selection.shapes = vec![id];
    h.state_mut().drawing.in_hand.tool = crate::ui::app::Tool2::Nodes;
    h.run();
    let kinds = |h: &Harness<'static, App>| match &h.state().work.doc.vectors[0].prim() {
        Prim::Bezier { anchors, .. } => anchors.iter().map(|a| a.kind()).collect::<Vec<_>>(),
        _ => panic!("still a curve"),
    };
    use crate::bezier::Kind;
    // Nothing picked: the kinds can't be chosen yet.
    assert!(h.query_by_label("No point picked.").is_some());
    // Two points picked, the second with Shift: both become sharp, then smart.
    let a = h.state().drawing.view2d.camera.to_screen([4.0, 4.0]);
    click_at(&mut h, a);
    assert_eq!(h.state().work.selection.picked_nodes, [(id, 1)]);
    let b = h.state().drawing.view2d.camera.to_screen([6.0, 2.0]);
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::SHIFT));
    h.run();
    click_at(&mut h, b);
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    h.run();
    assert!(h.query_by_label("2 points picked.").is_some());
    click(&mut h, "Sharp point");
    assert_eq!(kinds(&h)[1..3], [Kind::Sharp, Kind::Sharp]);
    click(&mut h, "Smart point");
    assert_eq!(kinds(&h)[1..3], [Kind::Smart, Kind::Smart]);
    // A smart point follows its neighbour when that one is dragged.
    let before = match &h.state().work.doc.vectors[0].prim() {
        Prim::Bezier { anchors, .. } => anchors[2],
        _ => panic!("the shape is still a curve"),
    };
    h.state_mut().work.selection.picked_nodes.clear();
    let end = h.state().drawing.view2d.camera.to_screen([8.0, 4.0]);
    let up = h.state().drawing.view2d.camera.to_screen([8.0, 7.0]);
    drag(&mut h, end, up);
    let after = match &h.state().work.doc.vectors[0].prim() {
        Prim::Bezier { anchors, .. } => anchors[2],
        _ => panic!("the shape is still a curve"),
    };
    assert!(after.on[1] > before.on[1] + 0.3, "{before:?} {after:?}");
    // Smooth again from the panel.
    h.state_mut().work.selection.picked_nodes = vec![(id, 1)];
    h.run();
    click(&mut h, "Smooth point");
    assert_eq!(kinds(&h)[1], Kind::Smooth);
    // Close leaves the node tool.
    click(&mut h, "Close");
    assert_eq!(h.state().drawing.in_hand.tool, crate::ui::app::Tool2::Select);
    assert!(h.state().work.selection.picked_nodes.is_empty());
    // And the pencil's own Close.
    h.state_mut().drawing.in_hand.tool = crate::ui::app::Tool2::Pencil;
    h.run();
    click(&mut h, "Close");
    assert_eq!(h.state().drawing.in_hand.tool, crate::ui::app::Tool2::Select);
}

/// Points added and taken away on a curve with the node tool, and a rectangle made a curve first.
#[test]
fn points_are_added_and_taken_away_on_a_curve() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().drawing.view2d.snap = false;
    let id = h.state().work.doc.vectors[0].id();
    h.state_mut().work.selection.shapes = vec![id];
    h.state_mut().drawing.in_hand.tool = crate::ui::app::Tool2::Nodes;
    h.run();
    // The square (a plain shape) made a curve with a corner at each of its four points.
    click(&mut h, "Make it a curve with points");
    let anchors = |h: &Harness<'static, App>| match &h.state().work.doc.vectors[0].prim() {
        Prim::Bezier { anchors, .. } => anchors.clone(),
        _ => panic!("a curve now"),
    };
    assert_eq!(anchors(&h).len(), 4);
    // A double click in the middle of its bottom side adds a point there.
    let (lo, hi) = box_of(&h, id);
    let mid = [(lo[0] + hi[0]) / 2.0, lo[1]];
    let at = h.state().drawing.view2d.camera.to_screen(mid);
    h.ctx.options_mut(|o| o.input_options.max_double_click_delay = 3.0);
    for _ in 0..20 {
        h.step();
    }
    click_at(&mut h, at);
    click_at(&mut h, at);
    let a = anchors(&h);
    assert_eq!(a.len(), 5, "a point added");
    assert!(a.iter().any(|p| (p.at[0] - mid[0]).abs() < 0.05 && (p.at[1] - mid[1]).abs() < 1e-6));
    assert_eq!(box_of(&h, id), (lo, hi), "the shape hasn't changed");
    assert_eq!(h.state().work.selection.picked_nodes.len(), 1, "the new point is picked");
    // Delete takes the picked point away; the shape stays.
    h.key_press(egui::Key::Delete);
    h.run();
    assert_eq!(anchors(&h).len(), 4);
    assert_eq!(h.state().work.doc.vectors.len(), 1, "the shape is still there");
}

/// The node tool, continued: points picked with a box, moved with the arrow keys, a line cut at a
/// point, and a line opened and closed.
#[test]
fn points_picked_with_a_box_nudged_cut_and_lines_closed() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().drawing.view2d.snap = false;
    let id = h.state().work.doc.vectors[0].id();
    h.state_mut().work.selection.shapes = vec![id];
    h.state_mut().drawing.in_hand.tool = crate::ui::app::Tool2::Nodes;
    h.run();
    click(&mut h, "Make it a curve with points");
    let anchors = |h: &Harness<'static, App>, id: u64| match &h.state().work.doc.vectors.iter().find(|v| v.id() == id).unwrap().prim() {
        Prim::Bezier { anchors, closed } => (anchors.clone(), *closed),
        _ => panic!("a curve"),
    };
    // A box around the two bottom corners picks them.
    let (lo, hi) = box_of(&h, id);
    let a = h.state().drawing.view2d.camera.to_screen([lo[0] - 0.3, lo[1] - 0.3]);
    let b = h.state().drawing.view2d.camera.to_screen([hi[0] + 0.3, lo[1] + 0.3]);
    drag(&mut h, a, b);
    assert_eq!(h.state().live_picked_nodes().len(), 2, "{:?}", h.state().work.selection.picked_nodes);
    // The right arrow moves them, and only them.
    h.key_press(egui::Key::ArrowRight);
    h.run();
    let (pts, _) = anchors(&h, id);
    let moved = pts.iter().filter(|p| p.at[1] < lo[1] + 1e-9 && p.at[0] > lo[0] + 1e-9).count();
    assert_eq!(moved, 2, "{pts:?}");
    assert!(pts.iter().any(|p| (p.at[0] - lo[0]).abs() < 1e-9 && (p.at[1] - hi[1]).abs() < 1e-9), "the top left stays");
    // The closed square opened at one picked point: it starts and ends there.
    h.state_mut().work.selection.picked_nodes = vec![(id, 1)];
    h.run();
    click(&mut h, "Cut at the point");
    let (pts, closed) = anchors(&h, id);
    assert!(!closed && pts.len() == 5 && pts[0].at == pts[4].at);
    // Cut again in the middle of the open line: two shapes.
    h.state_mut().work.selection.picked_nodes = vec![(id, 2)];
    h.run();
    click(&mut h, "Cut at the point");
    assert_eq!(h.state().work.doc.vectors.len(), 2);
    let other = h.state().work.doc.vectors[1].id();
    assert_eq!(anchors(&h, id).0.len(), 3);
    assert_eq!(anchors(&h, other).0.len(), 3);
    // One of them closed, then opened again.
    h.state_mut().work.selection.shapes = vec![id];
    h.run();
    click(&mut h, "Close the line");
    assert!(anchors(&h, id).1);
    click(&mut h, "Open the line");
    assert!(!anchors(&h, id).1);
}

#[test]
fn a_stretch_of_line_is_dragged_whole_with_the_node_tool() {
    let (mut h, id) = job_with_shape(Prim::Rect { c: [5.0, 5.0], w: 6.0, h: 4.0, corner: 0.0 });
    h.state_mut().drawing.in_hand.tool = crate::ui::app::Tool2::Nodes;
    h.run();
    // The right side of the rectangle, one unit to the right: the two others stretch with it.
    let (from, to) = (h.state().drawing.view2d.camera.to_screen([8.0, 5.5]), h.state().drawing.view2d.camera.to_screen([9.0, 5.5]));
    drag(&mut h, from, to);
    let (lo, hi) = box_of(&h, id);
    assert!((lo[0] - 2.0).abs() < 1e-9 && (hi[0] - 9.0).abs() < 0.02 && is_square(h.state(), id), "{lo:?} {hi:?}");
    click(&mut h, "Undo");
    assert!((box_of(&h, id).1[0] - 8.0).abs() < 1e-9);
    // As a curve with points: the same, and Alt bends it, its ends staying.
    click(&mut h, "Make it a curve with points");
    let (from, to) = (h.state().drawing.view2d.camera.to_screen([5.0, 7.0]), h.state().drawing.view2d.camera.to_screen([5.0, 8.0]));
    drag(&mut h, from, to);
    assert!((box_of(&h, id).1[1] - 8.0).abs() < 0.02);
    let ends = |h: &Harness<'static, App>| match &h.state().work.doc.vectors[0].prim() {
        Prim::Bezier { anchors, .. } => anchors.iter().map(|a| a.at).collect::<Vec<_>>(),
        _ => panic!("a curve"),
    };
    let before = ends(&h);
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::ALT));
    let (from, to) = (h.state().drawing.view2d.camera.to_screen([5.0, 8.0]), h.state().drawing.view2d.camera.to_screen([5.0, 9.0]));
    drag(&mut h, from, to);
    assert_eq!(ends(&h), before, "bent, its ends stay");
    let top = box_of(&h, id).1[1];
    assert!(top > 8.5 && top < 9.1, "bent up to the pointer: {top}");
}

#[test]
fn two_ends_picked_join_into_one_line() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let curve = |p: [f64; 2], q: [f64; 2]| Prim::Bezier {
        anchors: vec![crate::bezier::Anchor::corner(p), crate::bezier::Anchor::corner(q)],
        closed: false,
    };
    for prim in [curve([2.0, 2.0], [6.0, 2.0]), curve([2.0, 5.0], [6.0, 5.0])] {
        h.state_mut().work.doc.add_vector(prim.paths(), prim);
    }
    let ids: Vec<u64> = h.state().work.doc.vectors.iter().map(|v| v.id()).collect();
    h.state_mut().work.selection.shapes = vec![ids[0]];
    h.state_mut().drawing.in_hand.tool = crate::ui::app::Tool2::Nodes;
    h.run();
    // The right end of the first, then (Shift) the other line and its right end.
    let at = h.state().drawing.view2d.camera.to_screen([6.0, 2.0]);
    click_at(&mut h, at);
    let shift_click = |h: &mut Harness<'static, App>, p: [f64; 2]| {
        let at = h.state().drawing.view2d.camera.to_screen(p);
        h.event(egui::Event::ModifiersChanged(egui::Modifiers::SHIFT));
        click_at(h, at);
        h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
        h.run();
    };
    shift_click(&mut h, [4.0, 5.0]);
    assert_eq!(h.state().work.selection.shapes, ids, "both lines are being edited");
    h.state_mut().work.selection.picked_nodes.push((ids[1], 1));
    h.run();
    click(&mut h, "Join the ends with a straight line");
    assert_eq!(h.state().work.doc.vectors.len(), 1);
    let pts = h.state().work.doc.vectors[0].paths[0].pts.clone();
    assert_eq!(pts, [[2.0, 2.0], [6.0, 2.0], [6.0, 5.0], [2.0, 5.0]]);
    // Its own two ends close it, from the right-click menu.
    h.state_mut().work.selection.picked_nodes = vec![(ids[0], 0), (ids[0], 3)];
    h.run();
    click(&mut h, "Join the ends with a straight line");
    assert!(h.state().work.doc.vectors[0].paths[0].closed);
    assert!(h.state().ends_to_join().is_none());
}

#[test]
fn a_shape_form_leads_straight_to_its_points() {
    let (mut h, id) = job_with_shape(Prim::Circle { c: [5.0, 5.0], r: 2.0 });
    click(&mut h, "Draw circle");
    click(&mut h, "Edit its points");
    assert!(h.state().drawing.in_hand.tool == crate::ui::app::Tool2::Nodes && matches!(h.state().drawing.in_hand.form, LeftForm::None));
    assert_eq!(h.state().work.selection.shapes, [id]);
    let Prim::Bezier { anchors, closed: true } = &h.state().work.doc.vectors[0].prim() else { panic!("a curve with points") };
    assert!(anchors.len() <= 8, "{} points", anchors.len());
    // The N key does the same from the form.
    click(&mut h, "Undo");
    h.state_mut().drawing.in_hand.tool = crate::ui::app::Tool2::Select;
    h.run();
    click(&mut h, "Draw circle");
    h.key_press(egui::Key::N);
    h.run();
    assert!(
        matches!(h.state().work.doc.vectors[0].prim(), Prim::Bezier { .. })
            && h.state().drawing.in_hand.tool == crate::ui::app::Tool2::Nodes
    );
}

/// Drags a point from `from` to `to` (screen), Shift held after the press when `shift`; also what the
/// drag was lined up with just before it was let go.
fn drag_point_holding(h: &mut Harness<'static, App>, from: egui::Pos2, to: egui::Pos2, shift: bool) -> [Option<[f64; 2]>; 2] {
    h.hover_at(from);
    h.run();
    h.drag_at(from);
    h.run();
    if shift {
        h.event(egui::Event::ModifiersChanged(Modifiers::SHIFT));
    }
    h.hover_at(from + (to - from) * 0.5);
    h.run();
    h.hover_at(to);
    h.run();
    let lined = match h.state().drawing.view2d.drag {
        Drag::Node { lined_up, .. } | Drag::Handle { lined_up, .. } => lined_up,
        _ => panic!("still dragging a point"),
    };
    h.drop_at(to);
    h.run();
    h.event(egui::Event::ModifiersChanged(Modifiers::NONE));
    h.run();
    lined
}

/// The person's request: a point dragged with Shift lines up with the other points of its shape.
#[test]
fn shift_lines_a_dragged_point_up_with_the_others_of_its_shape() {
    for shift in [false, true] {
        // A square from 2 to 4 each way; its corner at 2,2 taken to just right of x = 4, low down.
        let mut h = job_with_square([3.0, 3.0]);
        h.state_mut().drawing.view2d.snap = false;
        h.state_mut().drawing.in_hand.tool = crate::ui::app::Tool2::Nodes;
        h.run();
        let from = h.state().drawing.view2d.camera.to_screen([2.0, 2.0]);
        let to = h.state().drawing.view2d.camera.to_screen([4.0, 1.0]) + egui::vec2(2.0, 0.0);
        let lined = drag_point_holding(&mut h, from, to, shift);
        let now = h.state().work.doc.vectors[0].paths[0].pts[0];
        if shift {
            assert_eq!(now[0], 4.0, "{now:?}");
            assert!(lined[0].is_some_and(|p| p[0] == 4.0) && lined[1].is_none(), "{lined:?}");
        } else {
            assert!(now[0] > 4.0 + 1e-6, "no Shift, no lining up: {now:?}");
            assert_eq!(lined, [None, None]);
        }
        assert!((now[1] - 1.0).abs() < 0.05, "{now:?}");
    }
}

/// The same for a curve's anchor: it lines up with the curve's other anchors.
#[test]
fn shift_lines_a_curve_anchor_up_with_the_others() {
    for shift in [false, true] {
        let mut h = harness();
        click(&mut h, "Start a new project");
        click(&mut h, "OK");
        h.state_mut().drawing.view2d.snap = false;
        let anchors = crate::bezier::through(&[[2.0, 2.0], [4.0, 4.0], [6.0, 2.0]], false);
        let prim = Prim::Bezier { anchors, closed: false };
        let id = h.state_mut().work.doc.add_vector(prim.paths(), prim);
        h.state_mut().work.selection.shapes = vec![id];
        h.state_mut().drawing.in_hand.tool = crate::ui::app::Tool2::Nodes;
        h.run();
        let from = h.state().drawing.view2d.camera.to_screen([6.0, 2.0]);
        let to = h.state().drawing.view2d.camera.to_screen([4.0, 1.0]) + egui::vec2(2.0, 0.0);
        let lined = drag_point_holding(&mut h, from, to, shift);
        let Prim::Bezier { anchors, .. } = h.state().work.doc.vectors[0].prim() else { panic!("still a curve") };
        let now = anchors[2].at;
        if shift {
            assert_eq!(now[0], 4.0, "{now:?}");
            assert!(lined[0].is_some_and(|p| p == [4.0, 4.0]) && lined[1].is_none(), "{lined:?}");
        } else {
            assert!(now[0] > 4.0 + 1e-6, "{now:?}");
            assert_eq!(lined, [None, None]);
        }
    }
}
