//! Dimensions, angles and the measure tool.

use super::*;

#[test]
fn smart_dimension_with_clicks_then_type_a_value() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let id = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::open(vec![[2.0, 5.0], [6.0, 5.0]])], Prim::Free);
    h.run();
    click(&mut h, "Smart dimension");
    let (on, off) = (h.state().drawing.view2d.camera.to_screen([4.0, 5.0]), h.state().drawing.view2d.camera.to_screen([4.0, 8.0]));
    click_at(&mut h, on);
    assert_eq!(h.state().drawing.rules.picks.len(), 1);
    click_at(&mut h, off);
    assert_eq!(h.state().work.doc.constraints.len(), 1);
    assert!(h.state().drawing.rules.dim.edit.is_some());
    h.state_mut().drawing.rules.dim.text = "7".into();
    h.run();
    click(&mut h, "Set Value");
    assert!(h.state().drawing.rules.dim.edit.is_none());
    h.run();
    let v = h.state().work.doc.vectors.iter().find(|v| v.id() == id).unwrap();
    let (a, b) = (v.paths[0].pts[0], v.paths[0].pts[1]);
    assert!(((b[0] - a[0]).hypot(b[1] - a[1]) - 7.0).abs() < 1e-3);
}

#[test]
fn double_clicking_a_dimension_reopens_its_value_and_dragging_moves_its_label() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let id = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::open(vec![[2.0, 5.0], [6.0, 5.0]])], Prim::Free);
    assert!(h.state_mut().make_dimension(&[Elem::Seg { v: id, path: 0, seg: 0 }], DimMode::Smart));
    h.state_mut().drawing.rules.dim.edit = None;
    h.run();
    let label = h.state().dim_parts(&h.state().work.doc.constraints[0]).unwrap().label;
    h.hover_at(label);
    h.run();
    drag(&mut h, label, label + vec2(0.0, -40.0));
    let moved = h.state().dim_parts(&h.state().work.doc.constraints[0]).unwrap().label;
    assert!((moved.y - (label.y - 40.0)).abs() < 2.0, "{label:?} -> {moved:?}");
    h.state_mut().open_dimension(0);
    assert_eq!(h.state().drawing.rules.dim.edit, Some(0));
    assert_eq!(h.state().drawing.rules.dim.text, "4.0");
}

#[test]
fn the_value_box_explains_a_refused_value_and_stays_open() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let l = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::open(vec![[2.0, 5.0], [6.0, 5.0]])], Prim::Free);
    let s = h.state_mut();
    assert!(s.add_constraint(Kind::Fixed, &[Elem::Node { v: l, path: 0, node: 0 }]));
    assert!(s.make_dimension(&[Elem::Seg { v: l, path: 0, seg: 0 }], DimMode::Smart));
    assert!(s.add_constraint(Kind::Fixed, &[Elem::Node { v: l, path: 0, node: 1 }]));
    s.drawing.rules.dim.text = "9".into();
    h.run();
    click(&mut h, "Set Value");
    assert!(h.state().drawing.rules.dim.edit.is_some(), "the box stays open");
    assert!(h.state().drawing.rules.dim.error.as_deref().unwrap_or("").contains("can't be 9"), "{:?}", h.state().drawing.rules.dim.error);
    click(&mut h, "Keep As Is");
    assert!(h.state().drawing.rules.dim.edit.is_none());
    assert!(h.state().drawing.rules.dim.error.is_none());
    assert!(!h.state().drawing.rules.conflict);
}

#[test]
fn a_second_dimension_that_follows_from_the_first_is_a_reference() {
    let (mut h, id) = sketch_rect();
    let seg = |seg| Elem::Seg { v: id, path: 0, seg };
    assert!(h.state_mut().make_dimension(&[seg(0)], DimMode::Smart));
    h.state_mut().drawing.rules.dim.edit = None;
    // The opposite side can't differ: it is shown as a reference, and no value box opens.
    assert!(h.state_mut().make_dimension(&[seg(2)], DimMode::Smart));
    assert!(h.state().work.doc.constraints.last().unwrap().driven);
    assert!(h.state().drawing.rules.dim.edit.is_none());
    // A different direction is real information.
    assert!(h.state_mut().make_dimension(&[seg(1)], DimMode::Smart));
}

#[test]
fn a_dimension_keeps_a_rectangle_square_even_when_it_forgot_it_was_one() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let id = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([5.0, 5.0], 4.0, 2.0, 0.0))], Prim::Free);
    assert!(h.state_mut().make_dimension(&[Elem::Seg { v: id, path: 0, seg: 0 }], DimMode::Smart));
    h.state_mut().drawing.rules.dim.edit = None;
    let last = h.state().work.doc.constraints.len() - 1;
    assert!(h.state_mut().set_dimension(last, 6.0));
    h.run();
    assert!(is_square(h.state(), id));
    let (lo, hi) = crate::geom::bbox(&h.state().work.doc.vectors[0].paths).unwrap();
    assert!((hi[0] - lo[0] - 6.0).abs() < 1e-3, "{lo:?} {hi:?}");
}

/// The measure tool: dragging between two points shows their distance, angle and legs in its
/// panel; on "A shape", clicking a straight side of a rectangle measures that side and the
/// whole outline.
#[test]
fn the_measure_tool_measures_two_points_and_a_shape() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().drawing.view2d.snap = false;
    let id = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([5.0, 5.0], 4.0, 2.0, 0.0))], Prim::Free);
    h.state_mut().drawing.in_hand.tool = crate::ui::app::Tool2::Measure;
    h.run();
    let (a, b) = (h.state().drawing.view2d.camera.to_screen([1.0, 1.0]), h.state().drawing.view2d.camera.to_screen([4.0, 5.0]));
    drag(&mut h, a, b);
    let (p, q) = h.state().drawing.measure.line.unwrap();
    let d = (q[0] - p[0]).hypot(q[1] - p[1]);
    assert!((d - 5.0).abs() < 0.05, "3 across and 4 up: {d}");
    h.get_by_label("Two points");
    h.get_by_label("A shape").click();
    h.run();
    // The top side of the rectangle, from (3, 6) to (7, 6).
    let at = h.state().drawing.view2d.camera.to_screen([5.0, 6.0]);
    click_at(&mut h, at);
    let piece = h.state().inspected_piece().expect("a piece clicked");
    assert_eq!(h.state().drawing.measure.inspected.as_ref().unwrap().vector, id);
    assert_eq!(piece.kind, crate::geom::PieceKind::Line);
    assert!((piece.length - 4.0).abs() < 1e-9, "{}", piece.length);
}

/// With the measure tool, the point under the pointer catches on a shape's corner as soon as
/// the pointer comes near it, before any click: that is where the measure starts, and its mark
/// is drawn there.
#[test]
fn the_measure_tool_shows_where_its_point_catches() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([5.0, 5.0], 4.0, 2.0, 0.0))], Prim::Free);
    h.state_mut().drawing.in_hand.tool = crate::ui::app::Tool2::Measure;
    h.run();
    // Two pixels off the corner at (3, 4).
    let near = h.state().drawing.view2d.camera.to_screen([3.0, 4.0]) + egui::vec2(2.0, -2.0);
    h.hover_at(near);
    h.run();
    let at = h.state().drawing.measure.cursor.expect("the pointer's point");
    assert!((at[0] - 3.0).abs() < 1e-9 && (at[1] - 4.0).abs() < 1e-9, "caught on the corner: {at:?}");
    assert!(h.state().drawing.view2d.cursor.is_some_and(|w| h.state().smart_snap(w).is_some()), "its mark is the corner's");
}

/// The measure takes two clicks: after the first, the line follows the pointer; the second
/// places the other end and the measure stays. Escape drops a measure begun, and the tool stays.
#[test]
fn the_measure_takes_two_clicks() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().drawing.view2d.snap = false;
    h.state_mut().drawing.in_hand.tool = crate::ui::app::Tool2::Measure;
    h.run();
    let at = |h: &Harness<'static, App>, p: [f64; 2]| h.state().drawing.view2d.camera.to_screen(p);
    let a = at(&h, [1.0, 1.0]);
    click_at(&mut h, a);
    assert!(h.state().drawing.measure.pending, "the first point is placed");
    let b = at(&h, [4.0, 5.0]);
    h.hover_at(b);
    h.run();
    let (p, q) = h.state().drawing.measure.line.unwrap();
    assert!(((q[0] - p[0]).hypot(q[1] - p[1]) - 5.0).abs() < 0.05, "the line follows the pointer");
    click_at(&mut h, b);
    assert!(!h.state().drawing.measure.pending, "the second click ends it");
    let c = at(&h, [8.0, 8.0]);
    h.hover_at(c);
    h.run();
    let (p, q) = h.state().drawing.measure.line.unwrap();
    assert!(((q[0] - p[0]).hypot(q[1] - p[1]) - 5.0).abs() < 0.05, "the measure stays where it was placed");
    // A new one, dropped with Escape: the tool stays.
    click_at(&mut h, c);
    assert!(h.state().drawing.measure.pending);
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(!h.state().drawing.measure.pending && h.state().drawing.measure.line.is_none());
    assert_eq!(h.state().drawing.in_hand.tool, crate::ui::app::Tool2::Measure);
}

/// The person's requests: a right click leaves a shape's form; a dimension typed with a variable
/// shows the variable's name beside its value.
#[test]
fn right_click_leaves_a_shape_form_and_dimensions_name_their_variable() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().start_draw(crate::project::DrawKind::Circle);
    h.run();
    assert!(matches!(h.state().drawing.in_hand.form, LeftForm::Draw(_)));
    let at = h.state().layout.view_rect.center();
    h.hover_at(at);
    h.run();
    h.event(egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Secondary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    h.event(egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Secondary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    h.run();
    assert!(matches!(h.state().drawing.in_hand.form, LeftForm::None), "the form is closed");
    // A dimension typed as {len}*2 says so on the drawing.
    h.state_mut().set_variables(vec![crate::formula::Variable { name: "len".into(), value: 3.0 }]).unwrap();
    let line = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::open(vec![[2.0, 8.0], [6.0, 8.0]])], Prim::Free);
    assert!(h.state_mut().make_dimension(&[Elem::Seg { v: line, path: 0, seg: 0 }], DimMode::Smart));
    h.run();
    h.state_mut().drawing.rules.dim.text = "{len}*2".into();
    h.run();
    click(&mut h, "Set Value");
    let c = h.state().work.doc.constraints[0].clone();
    assert_eq!(h.state().dim_parts(&c).unwrap().text, "6.0 (len*2)");
    // A plain number shows alone.
    h.state_mut().open_dimension(0);
    h.state_mut().drawing.rules.dim.text = "5".into();
    h.run();
    click(&mut h, "Set Value");
    let c = h.state().work.doc.constraints[0].clone();
    assert_eq!(h.state().dim_parts(&c).unwrap().text, "5.0");
}

/// The person's requests about dimensions and rules: Escape cancels a dimension just made; a
/// variable typed that doesn't exist is made; the angle rule is in the menu; the last shape picked
/// for a rule stays put; the toolpath list has a line for each sheet.
#[test]
fn dimension_box_rules_and_sheet_lines() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let line = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::open(vec![[2.0, 8.0], [6.0, 8.0]])], Prim::Free);
    // Escape takes away a dimension just made.
    assert!(h.state_mut().make_dimension(&[Elem::Seg { v: line, path: 0, seg: 0 }], DimMode::Smart));
    h.run();
    h.run();
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(h.state().work.doc.constraints.is_empty() && h.state().drawing.rules.dim.edit.is_none());
    // A click on the drawing away from the box does too.
    assert!(h.state_mut().make_dimension(&[Elem::Seg { v: line, path: 0, seg: 0 }], DimMode::Smart));
    h.run();
    h.run();
    let away = h.state().layout.view_rect.left_bottom() + vec2(30.0, -30.0);
    click_at(&mut h, away);
    assert!(
        h.state().work.doc.constraints.is_empty() && h.state().drawing.rules.dim.edit.is_none(),
        "{:?}",
        h.state().work.doc.constraints.len()
    );
    // A variable named in the box that doesn't exist is made, keeping the length (4) as it is.
    assert!(h.state_mut().make_dimension(&[Elem::Seg { v: line, path: 0, seg: 0 }], DimMode::Smart));
    h.run();
    h.state_mut().drawing.rules.dim.text = "{side}*2".into();
    h.run();
    click(&mut h, "Set Value");
    let side = h.state().work.doc.variables.iter().find(|v| v.name == "side").map(|v| v.value);
    assert_eq!(side, Some(2.0));
    assert!((h.state().work.doc.constraints[0].value - 4.0).abs() < 1e-9);
    // The angle rule, from the menu.
    h.state_mut().layout.left_tab = crate::ui::app::LeftTab::Drawing;
    h.run();
    click(&mut h, "Rules");
    click(&mut h, Kind::Angle.name());
    assert!(matches!(&h.state().drawing.in_hand.form, LeftForm::Xform(f) if f.constraint == Some(Kind::Angle)));
    h.key_press(egui::Key::Escape);
    h.run();
    // Two lines made parallel: the first picked turns, the last stays as it was.
    let a = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::open(vec![[1.0, 1.0], [5.0, 2.0]])], Prim::Free);
    let b = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::open(vec![[1.0, 4.0], [5.0, 4.0]])], Prim::Free);
    let seg = |v| Elem::Seg { v, path: 0, seg: 0 };
    assert!(h.state_mut().add_constraint(Kind::Parallel, &[seg(a), seg(b)]));
    let pts = |h: &Harness<'static, App>, id| h.state().work.doc.vectors.iter().find(|v| v.id() == id).unwrap().paths[0].pts.clone();
    assert_eq!(pts(&h, b), [[1.0, 4.0], [5.0, 4.0]], "the last picked stays put");
    let pa = pts(&h, a);
    assert!((pa[0][1] - pa[1][1]).abs() < 1e-6, "the first turned level: {pa:?}");
    // Two sheets: the toolpath list has a line for each, named after it.
    h.state_mut().add_sheet();
    h.state_mut().rename_sheet(1, "Walnut");
    h.state_mut().layout.persona = crate::ui::app::Persona::Machining;
    h.state_mut().machining.right_open = true;
    h.state_mut().machining.right = RightMode::List;
    h.run();
    // The list's lines say "Show this sheet and its toolpaths" when pointed at; the first shows it.
    assert!(h.get_all_by_label("Walnut").count() >= 2, "a line in the list besides the tab");
    let lines: Vec<egui::Rect> = h.get_all_by_label("Sheet 1").map(|n| n.rect()).collect();
    let in_list = lines.into_iter().find(|r| r.left() < 400.0).expect("the first sheet's line in the list");
    click_at(&mut h, in_list.center());
    assert_eq!(h.state().work.doc.active_sheet, 0);
}

/// The person's report: the arc of an angle dimension was drawn outside the corner. It sits between
/// the two lines, whichever way they were drawn.
#[test]
fn an_angle_arc_sits_between_its_lines() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    // A corner at (100, 100): one line going right from it, the other coming up to it from below.
    let right = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::open(vec![[100.0, 100.0], [200.0, 100.0]])], Prim::Free);
    let down = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::open(vec![[100.0, 0.0], [100.0, 100.0]])], Prim::Free);
    for (a, b) in [(right, down), (down, right)] {
        h.state_mut().work.doc.constraints.clear();
        assert!(h.state_mut().add_constraint(Kind::Angle, &[Elem::Seg { v: a, path: 0, seg: 0 }, Elem::Seg { v: b, path: 0, seg: 0 }]));
        h.run();
        let c = h.state().work.doc.constraints[0].clone();
        assert!((c.shown_value(&h.state().work.doc) - 90.0).abs() < 1e-6, "{}", c.value);
        let parts = h.state().dim_parts(&c).unwrap();
        let corner = h.state().drawing.view2d.camera.to_screen([100.0, 100.0]);
        // Every point of the arc to the right of the corner and below it on the screen.
        for (p, q) in &parts.lines {
            for pt in [p, q] {
                assert!(pt.x >= corner.x - 0.5 && pt.y >= corner.y - 0.5, "{pt:?} vs corner {corner:?}");
            }
        }
        assert!(parts.label.x > corner.x && parts.label.y > corner.y);
    }
}

/// An angle dimension shows the angle seen between its lines where they meet (52°, not 128°), and
/// a value typed there turns the lines to it, whichever way they were drawn.
#[test]
fn an_angle_shows_and_takes_the_angle_seen() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let a = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::open(vec![[100.0, 50.0], [130.0, 100.0]])], Prim::Free);
    let b = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::open(vec![[100.0, 50.0], [140.0, 55.0]])], Prim::Free);
    let seg = |v| Elem::Seg { v, path: 0, seg: 0 };
    assert!(h.state_mut().add_constraint(Kind::Angle, &[seg(a), seg(b)]));
    h.run();
    let seen = |h: &Harness<'static, App>| {
        let c = h.state().work.doc.constraints[0].clone();
        c.shown_value(&h.state().work.doc)
    };
    let angle = |p: [f64; 2], q: [f64; 2]| (q[1] - p[1]).atan2(q[0] - p[0]);
    let between = (angle([100.0, 50.0], [130.0, 100.0]) - angle([100.0, 50.0], [140.0, 55.0])).to_degrees();
    assert!((seen(&h) - between).abs() < 1e-6, "{} vs {between}", seen(&h));
    let c = h.state().work.doc.constraints[0].clone();
    assert!(h.state().dim_parts(&c).unwrap().text.starts_with(&format!("{:.2}", between)));
    // Typed 30 as seen: the lines end up 30° apart at their corner.
    assert!(h.state_mut().set_dimension(0, 30.0));
    h.run();
    h.run();
    let pts = |id| h.state().work.doc.vectors.iter().find(|v| v.id() == id).unwrap().paths[0].pts.clone();
    let (pa, pb) = (pts(a), pts(b));
    let now = (angle(pa[0], pa[1]) - angle(pb[0], pb[1])).to_degrees().abs();
    assert!((now - 30.0).abs() < 1e-3, "{now}");
    assert!((seen(&h) - 30.0).abs() < 1e-3);
}

#[test]
fn a_dimensions_handles_move_its_ends_its_line_and_its_text() {
    let (mut h, _) = job_with_shape(Prim::Rect { c: [5.0, 4.0], w: 6.0, h: 4.0, corner: 0.0 });
    let f = crate::ui::app::XformForm::new(crate::ui::app::Xform::Dimension, &h.state().work.doc.job);
    h.state_mut().add_dimension([2.0, 6.0], [8.0, 6.0], crate::ui::drawing::types::DimKind::Length, &f);
    h.run();
    let grip = |h: &Harness<'static, App>, g: Grip| h.state().dimension_handles().into_iter().find(|(k, _)| *k == g).unwrap().1;
    let line = |h: &Harness<'static, App>| h.state().work.doc.vectors[1].paths[2].pts.clone();
    let scale = h.state().drawing.view2d.camera.scale;
    // Its line, further out.
    let before = line(&h);
    let at = grip(&h, Grip::Line);
    drag(&mut h, at, at + vec2(0.0, -scale));
    let after = line(&h);
    assert!((after[0][1] - before[0][1] - 1.0).abs() < 0.1, "{before:?} {after:?}");
    // An end, caught on the rectangle's top left corner from its right one.
    let (at, to) = (grip(&h, Grip::To), h.state().drawing.view2d.camera.to_screen([5.0, 6.0]));
    drag(&mut h, at, to);
    let pts = line(&h);
    assert!((pts[1][0] - 5.0).abs() < 0.05, "{pts:?}");
    // Its text alone.
    let (kept, at) = (line(&h), grip(&h, Grip::Text));
    drag(&mut h, at, at + vec2(scale, 0.0));
    assert_eq!(line(&h), kept);
    let moved = grip(&h, Grip::Text).x - at.x;
    assert!((moved - scale).abs() < 4.0, "{moved}");
    // Each drag its own undo step.
    for _ in 0..3 {
        click(&mut h, "Undo");
    }
    assert_eq!(line(&h), before);
}

#[test]
fn every_dimension_and_badge_can_be_moved_aside() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let s = h.state_mut();
    let l = s.work.doc.add_vector(vec![crate::geom::Path::open(vec![[2.0, 5.0], [6.0, 5.0]])], Prim::Free);
    let m = s.work.doc.add_vector(vec![crate::geom::Path::open(vec![[2.0, 5.0], [4.0, 8.0]])], Prim::Free);
    let c = s
        .work
        .doc
        .add_vector(vec![crate::geom::Path::closed(crate::geom::circle([9.0, 3.0], 1.0))], Prim::Circle { c: [9.0, 3.0], r: 1.0 });
    let d = s
        .work
        .doc
        .add_vector(vec![crate::geom::Path::closed(crate::geom::circle([12.0, 4.5], 0.5))], Prim::Circle { c: [12.0, 4.5], r: 0.5 });
    assert!(s.make_dimension(&[Elem::Seg { v: l, path: 0, seg: 0 }], DimMode::Smart));
    assert!(s.make_dimension(&[Elem::Seg { v: l, path: 0, seg: 0 }, Elem::Seg { v: m, path: 0, seg: 0 }], DimMode::Smart));
    assert!(s.make_dimension(&[Elem::Round { v: c }], DimMode::Smart));
    assert!(s.make_dimension(&[Elem::Centre { v: c }, Elem::Centre { v: d }], DimMode::Smart));
    assert!(s.make_dimension(&[Elem::Centre { v: c }, Elem::Centre { v: d }], DimMode::Horizontal));
    s.drawing.rules.dim.edit = None;
    h.run();
    for i in 0..h.state().work.doc.constraints.len() {
        let kind = h.state().work.doc.constraints[i].kind;
        let before = h.state().dim_parts(&h.state().work.doc.constraints[i]).unwrap();
        drag(&mut h, before.label, before.label + vec2(25.0, -30.0));
        h.state_mut().drawing.rules.dim.edit = None;
        h.run();
        let after = h.state().dim_parts(&h.state().work.doc.constraints[i]).unwrap();
        assert!((after.label - before.label - vec2(25.0, -30.0)).length() < 2.0, "{kind:?}: the text follows");
        let lines_moved = after.lines.iter().zip(&before.lines).any(|(a, b)| (a.0 - b.0).length() > 2.0 || (a.1 - b.1).length() > 2.0);
        assert!(lines_moved, "{kind:?}: its lines and arrows follow");
    }
    // A relation's badge moves aside too, and a click on it still chooses it.
    assert!(h.state_mut().add_constraint(Kind::Equal, &[Elem::Round { v: c }, Elem::Round { v: d }]));
    h.run();
    let rule = h.state().work.doc.constraints.len() - 1;
    let badge = h.state().rule_chips().into_iter().find(|(n, _)| *n == rule).unwrap().1.center();
    drag(&mut h, badge, badge + vec2(30.0, 20.0));
    let moved = h.state().rule_chips().into_iter().find(|(n, _)| *n == rule).unwrap().1.center();
    assert!((moved - badge - vec2(30.0, 20.0)).length() < 2.0, "{badge:?} -> {moved:?}");
    click_at(&mut h, moved);
    assert_eq!(h.state().drawing.rules.selected, Some(rule));
}
