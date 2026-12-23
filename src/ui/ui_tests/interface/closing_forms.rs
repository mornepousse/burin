//! The small cross at the top of a side panel's form: it closes the form as the button at its foot does.

use super::*;

/// The name of the cross at the right of a form's title.
const CROSS: &str = "Close the form";

#[test]
fn a_drawing_form_and_every_transform_close_from_the_cross_at_their_top() {
    let mut h = job_with_square([3.0, 3.0]);
    let shapes = h.state().work.doc.vectors.len();
    for label in ["Move", "Set size", "Mirror", "Alignment tools", "Trim lines", "Vector validator", "Dimensions"] {
        click(&mut h, label);
        assert!(matches!(h.state().drawing.in_hand.form, LeftForm::Xform(_)), "{label}");
        click(&mut h, CROSS);
        assert!(matches!(h.state().drawing.in_hand.form, LeftForm::None), "{label} closes");
    }
    click(&mut h, "Draw circle");
    assert!(matches!(h.state().drawing.in_hand.form, LeftForm::Draw(_)));
    click(&mut h, CROSS);
    assert!(matches!(h.state().drawing.in_hand.form, LeftForm::None), "closed as by its Close button");
    assert_eq!(h.state().work.doc.vectors.len(), shapes, "nothing drawn, nothing applied");
    click(&mut h, "Draw lines");
    click(&mut h, CROSS);
    assert!(matches!(h.state().drawing.in_hand.form, LeftForm::None), "the line form too");
}

#[test]
fn the_tool_panels_close_from_their_cross() {
    let mut h = job_with_square([3.0, 3.0]);
    for label in ["Measure distance", "Pencil: draw by hand"] {
        click(&mut h, label);
        assert_ne!(h.state().drawing.in_hand.tool, Tool2::Select, "{label}");
        click(&mut h, CROSS);
        assert_eq!(h.state().drawing.in_hand.tool, Tool2::Select, "{label} closes");
    }
}

#[test]
fn the_cross_of_the_job_setup_cancels_it() {
    let mut h = job_with_square([5.0, 5.0]);
    let steps = h.state().work.undo.len();
    click(&mut h, "Stock & origin...");
    h.state_mut().work.doc.job.set_width(30.0);
    h.run();
    click(&mut h, CROSS);
    assert!(matches!(h.state().drawing.in_hand.form, LeftForm::None));
    assert_eq!(h.state().work.doc.job.width(), 10.0, "nothing kept, as with Cancel");
    assert_eq!(h.state().work.undo.len(), steps);
}

#[test]
fn a_toolpath_form_closes_from_its_cross() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().machining.right_open = true;
    h.run();
    let made = h.state().work.doc.toolpaths.len();
    click(&mut h, "Profile toolpath");
    assert!(matches!(h.state().machining.right, RightMode::Op { .. }));
    click(&mut h, CROSS);
    assert!(matches!(h.state().machining.right, RightMode::List));
    assert_eq!(h.state().work.doc.toolpaths.len(), made, "nothing calculated");
}

#[test]
fn the_cross_of_the_material_form_cancels_it() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().machining.right_open = true;
    h.run();
    click(&mut h, "Set...");
    assert!(matches!(h.state().machining.right, RightMode::Material(_)));
    h.state_mut().work.doc.job.set_thickness(2.0);
    h.run();
    click(&mut h, CROSS);
    assert!(matches!(h.state().machining.right, RightMode::List));
    assert_eq!(h.state().work.doc.job.thickness(), 0.5, "put back, as with Cancel");
}
