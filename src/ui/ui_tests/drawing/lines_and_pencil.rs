//! Drawing with the lines tool and the pencil.

use super::*;

#[test]
fn lines_tool_builds_a_closed_shape() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    click(&mut h, "Draw lines");
    for p in [[2.0, 2.0], [5.0, 2.0], [5.0, 5.0]] {
        let at = h.state().drawing.view2d.camera.to_screen(p);
        click_at(&mut h, at);
    }
    let start = h.state().drawing.view2d.camera.to_screen([2.0, 2.0]);
    click_at(&mut h, start);
    let a = h.state();
    assert_eq!(a.work.doc.vectors.len(), 1, "clicking the first point closes the shape");
    assert!(a.work.doc.vectors[0].paths[0].closed);
    assert_eq!(a.work.doc.vectors[0].paths[0].pts.len(), 3);
}

/// With a point placed, digits typed over the sheet say where the next one goes; Up and Down
/// choose what they say, and Backspace takes the last point back.
#[test]
fn a_lines_next_point_is_typed_at_the_pointer() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    click(&mut h, "Draw lines");
    let at = h.state().drawing.view2d.camera.to_screen([2.0, 2.0]);
    click_at(&mut h, at);
    let start = h.state().drawing.in_hand.form.line_points().unwrap()[0];
    let type_in = |h: &mut Harness<'static, App>, text: &str| {
        h.event(egui::Event::Text(text.into()));
        h.run();
        h.key_press(egui::Key::Enter);
        h.run();
    };
    let off = |h: &Harness<'static, App>| {
        let p = *h.state().drawing.in_hand.form.line_points().unwrap().last().unwrap();
        [p[0] - start[0], p[1] - start[1]]
    };
    let close = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-6;
    // Toward the pointer, held level to the right.
    let to = h.state().drawing.view2d.camera.to_screen([6.0, 2.02]);
    h.hover_at(to);
    h.run();
    type_in(&mut h, "3");
    assert!(close(off(&h), [3.0, 0.0]), "{:?}", off(&h));
    // A length and an angle, then from the job's zero, then from the last point.
    h.key_press(egui::Key::ArrowDown);
    h.run();
    type_in(&mut h, "2,90");
    assert!(close(off(&h), [3.0, 2.0]), "{:?}", off(&h));
    h.key_press(egui::Key::ArrowDown);
    h.run();
    type_in(&mut h, "1,1");
    let zero = h.state().work.doc.job.origin();
    assert!(close(*h.state().drawing.in_hand.form.line_points().unwrap().last().unwrap(), [zero[0] + 1.0, zero[1] + 1.0]));
    h.key_press(egui::Key::Backspace);
    h.run();
    assert_eq!(h.state().drawing.in_hand.form.line_points().unwrap().len(), 3);
    h.key_press(egui::Key::ArrowDown);
    h.run();
    type_in(&mut h, "-1,0.5");
    assert!(close(off(&h), [2.0, 2.5]), "{:?}", off(&h));
    // With nothing typed, Enter ends the line as before.
    h.key_press(egui::Key::Enter);
    h.run();
    assert_eq!(h.state().work.doc.vectors.len(), 1);
    assert_eq!(h.state().work.doc.vectors[0].paths[0].pts.len(), 4);
    assert!(h.state().drawing.view2d.typed.is_empty());
}

/// A point placed with the button held and dragged bends the line: the shape is a curve.
#[test]
fn pulling_a_point_bends_the_line() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    click(&mut h, "Draw lines");
    let at = h.state().drawing.view2d.camera.to_screen([2.0, 2.0]);
    click_at(&mut h, at);
    let (from, to) = (h.state().drawing.view2d.camera.to_screen([5.0, 4.0]), h.state().drawing.view2d.camera.to_screen([6.0, 4.0]));
    drag(&mut h, from, to);
    let at = h.state().drawing.view2d.camera.to_screen([8.0, 2.0]);
    click_at(&mut h, at);
    assert_eq!(h.state().drawing.in_hand.form.line_points().unwrap().len(), 3);
    h.key_press(egui::Key::Enter);
    h.run();
    let Prim::Bezier { anchors, closed } = &h.state().work.doc.vectors[0].prim() else { panic!("a curve") };
    assert!(!closed && anchors.len() == 3);
    assert!(anchors[1].smooth && (anchors[1].on[0] - anchors[1].at[0] - 1.0).abs() < 0.1, "{:?}", anchors[1]);
    assert!(!anchors[0].smooth && !anchors[2].smooth);
    // The next line starts straight.
    let at = h.state().drawing.view2d.camera.to_screen([1.0, 1.0]);
    click_at(&mut h, at);
    assert!(h.state().drawing.in_hand.line_tool.bends.is_empty());
}

/// The line form: an angle typed while the length is still 0 is kept when the length is typed,
/// and Enter in a box adds the point typed. A line's next point is held at 0, 45, 90... degrees
/// when within 3 of one.
#[test]
fn a_line_keeps_its_typed_angle_enter_adds_the_point_and_angles_catch() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().start_draw(crate::project::DrawKind::Polyline);
    if let LeftForm::Draw(f) = &mut h.state_mut().drawing.in_hand.form {
        f.points = vec![[1.0, 1.0]];
    }
    h.run();
    // The boxes in order: X, Y, then Angle and L, then dx, dy. Each one's text chosen, then typed over.
    let type_in = |h: &mut Harness<'static, App>, k: usize, text: &str| {
        h.get_all_by_role(egui::accesskit::Role::TextInput).nth(k).unwrap().focus();
        h.run();
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.run();
        h.get_all_by_role(egui::accesskit::Role::TextInput).nth(k).unwrap().type_text(text);
        h.run();
    };
    type_in(&mut h, 2, "45");
    type_in(&mut h, 3, "2");
    let LeftForm::Draw(f) = &h.state().drawing.in_hand.form else { panic!("the line form") };
    assert!((f.step[0] - 45.0).abs() < 1e-9, "the angle stays 45: {:?}", f.step);
    h.key_press(egui::Key::Enter);
    h.run();
    let LeftForm::Draw(f) = &h.state().drawing.in_hand.form else { panic!("the line form") };
    assert_eq!(f.points.len(), 2, "Enter added the point");
    let p = f.points[1];
    let r = 2.0 / 2f64.sqrt();
    assert!((p[0] - (1.0 + r)).abs() < 1e-6 && (p[1] - (1.0 + r)).abs() < 1e-6, "{p:?}");
    // Angles catch: 2 degrees off level is level.
    h.state_mut().drawing.view2d.snap = false;
    let (at, held) = h.state().line_point([11.0, 1.0 + 10.0 * 2f64.to_radians().tan()], Some([1.0, 1.0]));
    assert_eq!(held, Some(0.0));
    assert!((at[1] - 1.0).abs() < 1e-9 && (at[0] - 11.0).abs() < 1e-9, "{at:?}");
    let (_, free) = h.state().line_point([11.0, 1.0 + 10.0 * 8f64.to_radians().tan()], Some([1.0, 1.0]));
    assert_eq!(free, None, "8 degrees off stays as it is");
}

/// The person's request, after their own drawing program: a pencil. A drag draws a smoothed line;
/// ending near the start closes it; starting on a selected open line's end carries it on.
#[test]
fn the_pencil_draws_closes_and_carries_on_lines() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().drawing.view2d.snap = false;
    h.state_mut().drawing.in_hand.tool = crate::ui::app::Tool2::Pencil;
    h.run();
    let stroke = |h: &mut Harness<'static, App>, pts: &[[f64; 2]]| {
        let screen: Vec<Pos2> = pts.iter().map(|p| h.state().drawing.view2d.camera.to_screen(*p)).collect();
        h.hover_at(screen[0]);
        h.run();
        h.drag_at(screen[0]);
        h.step();
        for p in &screen[1..] {
            h.hover_at(*p);
            h.step();
        }
        h.drop_at(*screen.last().unwrap());
        h.run();
    };
    // A wavy open line.
    let wave: Vec<[f64; 2]> = (0..=40).map(|i| [2.0 + i as f64 * 0.15, 5.0 + (i as f64 * 0.3).sin()]).collect();
    stroke(&mut h, &wave);
    assert_eq!(h.state().work.doc.vectors.len(), 1, "{}", h.state().work.notices.status);
    let line = h.state().work.doc.vectors[0].clone();
    assert!(!line.paths[0].closed && line.paths[0].pts.len() >= 3);
    let (lo, hi) = crate::geom::bbox(&line.paths).unwrap();
    assert!((lo[0] - 2.0).abs() < 0.1 && (hi[0] - 8.0).abs() < 0.1, "{lo:?} {hi:?}");
    // A loop ending where it began: closed.
    let ring: Vec<[f64; 2]> = (0..=48)
        .map(|i| {
            let t = std::f64::consts::TAU * i as f64 / 48.0;
            [5.0 + 1.5 * t.cos(), 2.0 + 1.5 * t.sin()]
        })
        .collect();
    stroke(&mut h, &ring);
    assert_eq!(h.state().work.doc.vectors.len(), 2);
    assert!(h.state().work.doc.vectors[1].paths[0].closed, "{}", h.state().work.notices.status);
    // From the end of the selected wave: it carries on, no new shape.
    h.state_mut().work.selection.shapes = vec![line.id()];
    let end = *line.paths[0].pts.last().unwrap();
    let more: Vec<[f64; 2]> = (0..=20).map(|i| [end[0] + i as f64 * 0.1, end[1] - i as f64 * 0.05]).collect();
    stroke(&mut h, &more);
    assert_eq!(h.state().work.doc.vectors.len(), 2, "carried on, not a new shape");
    let longer = h.state().work.doc.vectors.iter().find(|v| v.id() == line.id()).unwrap();
    let (_, hi2) = crate::geom::bbox(&longer.paths).unwrap();
    assert!(hi2[0] > end[0] + 1.5, "{hi2:?}");
}

/// A shaky hand: at the end of a string the pen draws a steadier line.
#[test]
fn the_pencil_on_a_string_draws_a_steady_line() {
    let mut rough = Vec::new();
    for string in [0.0, 40.0] {
        let mut h = harness();
        click(&mut h, "Start a new project");
        click(&mut h, "OK");
        h.state_mut().drawing.view2d.snap = false;
        h.state_mut().drawing.in_hand.tool = crate::ui::app::Tool2::Pencil;
        (h.state_mut().drawing.pencil.fidelity, h.state_mut().drawing.pencil.string_px) = (0.5, string);
        h.run();
        let shaky: Vec<Pos2> = (0..=60)
            .map(|i| {
                h.state().drawing.view2d.camera.to_screen([2.0 + i as f64 * 0.1, 5.0]) + vec2(0.0, if i % 2 == 0 { 5.0 } else { -5.0 })
            })
            .collect();
        h.hover_at(shaky[0]);
        h.run();
        h.drag_at(shaky[0]);
        h.step();
        for p in &shaky[1..] {
            h.hover_at(*p);
            h.step();
        }
        h.drop_at(*shaky.last().unwrap());
        h.run();
        let line = &h.state().work.doc.vectors[0].paths[0].pts;
        assert!(line.len() > 2);
        rough.push(line.windows(2).map(|w| (w[1][1] - w[0][1]).abs()).sum::<f64>());
    }
    assert!(rough[1] < rough[0] * 0.4, "{rough:?}");
}
