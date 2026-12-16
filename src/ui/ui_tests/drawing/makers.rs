//! The Make tab: families in tiles and models in rows, a model set and seen, its pieces placed with their
//! toolpaths.

use super::*;
use crate::cam::toolpath::OpKind;
use crate::project::Units;

/// A new project in millimetres, 600 by 400, 18 thick, the Make tab open on the hole pattern.
fn hole_pattern_open() -> Harness<'static, App> {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    {
        let job = &mut h.state_mut().work.doc.job;
        job.units = Units::Mm;
        job.set_width(600.0);
        job.set_height(400.0);
        job.set_thickness(18.0);
    }
    h.run();
    click(&mut h, "Make");
    click(&mut h, "Mechanical Parts");
    click(&mut h, "Hole Pattern");
    h
}

/// The tab scrolled down to its button, and the button clicked.
fn place(h: &mut Harness<'static, App>) {
    h.get_by_label("Place on the Sheet").scroll_to_me();
    h.run_steps(8);
    click(h, "Place on the Sheet");
}

/// The shapes in a piece called `name`.
fn named_pieces(a: &App, name: &str) -> usize {
    a.work.doc.pieces().rows().into_iter().filter(|r| r.name == name).count()
}

/// The circles drilled by the project's drilling toolpaths.
fn drilled(a: &App) -> usize {
    a.work.doc.toolpaths.iter().filter(|t| t.op.kind == OpKind::Drill).map(|t| t.op.source.len()).sum()
}

#[test]
fn the_make_tab_opens_and_lists_the_families() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    click(&mut h, "Make");
    assert!(h.state().layout.left_tab == crate::ui::app::LeftTab::Make);
    for family in ["Boxes", "Storage", "On the Wall", "Mechanical Parts", "Home and Workshop", "Games"] {
        assert!(h.query_by_label(family).is_some(), "{family} is shown");
    }
    // Only the families that have models can be opened.
    for open in ["Boxes", "Storage", "Mechanical Parts"] {
        assert!(!h.get_by_label(open).accesskit_node().is_disabled(), "{open} opens");
    }
    for empty in ["On the Wall", "Home and Workshop", "Games"] {
        assert!(h.get_by_label(empty).accesskit_node().is_disabled(), "{empty} has nothing yet");
    }
    click(&mut h, "Mechanical Parts");
    assert!(h.query_by_label("Hole Pattern").is_some());
}

#[test]
fn the_storage_family_lists_its_models() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    click(&mut h, "Make");
    click(&mut h, "Storage");
    for name in ["Compartment Tray", "Divider Tray", "Slanted Tray", "Drill Bit Box", "Spice Rack", "Bottle Stand"] {
        assert!(h.query_by_label(name).is_some(), "{name} is shown");
    }
    click(&mut h, "Compartment Tray");
    assert_eq!(h.state().shape_windows.makers.chosen().map(|m| m.key), Some("compartment_tray"));
}

#[test]
fn a_hole_pattern_is_placed_with_its_toolpaths() {
    let mut h = hole_pattern_open();
    place(&mut h);
    let a = h.state();
    let layer = a.work.doc.layers.iter().position(|l| l.name == "Hole Pattern").expect("a layer for the model");
    assert!(a.work.doc.vectors.iter().all(|v| v.layer == layer));
    assert_eq!(named_pieces(a, "Plate"), 1);
    // Holes of 5 with a cutter of 6: drilled, with one toolpath, through the board.
    let drills: Vec<_> = a.work.doc.toolpaths.iter().filter(|t| t.op.kind == OpKind::Drill).collect();
    assert_eq!(drills.len(), 1);
    assert!((drills[0].op.tool.in_units(true).dia - 5.0).abs() < 1e-9);
    assert!(drills[0].op.cut_depth >= 18.0f64.min(a.work.doc.job.deepest_allowed()) - 1e-9);
    assert_eq!(drilled(a), 12);
    // The plate is chosen and its profile is open, outside it, through, with tabs.
    assert_eq!(a.work.selection.shapes.len(), 1);
    let RightMode::Op { op, .. } = &a.machining.right else { panic!("no profile open") };
    assert_eq!(op.kind, OpKind::Profile);
    assert_eq!(op.side, Side::Outside);
    assert!(op.tabs);
    assert!(a.work.notices.status.contains("1 piece made."), "{}", a.work.notices.status);
}

#[test]
fn changing_a_setting_changes_the_preview() {
    let mut h = hole_pattern_open();
    let before = h.state().shape_windows.makers.preview_holes();
    assert_eq!(before, 12);
    h.state_mut().shape_windows.makers.set_value("columns", 2.0);
    h.run();
    assert_eq!(h.state().shape_windows.makers.preview_holes(), 6);
    place(&mut h);
    assert_eq!(drilled(h.state()), 6);
}

#[test]
fn one_undo_takes_everything_back() {
    let mut h = hole_pattern_open();
    place(&mut h);
    assert!(!h.state().work.doc.vectors.is_empty() && !h.state().work.doc.toolpaths.is_empty());
    // Away from the profile's form, so the key goes to the drawing.
    h.state_mut().machining.right = RightMode::List;
    h.run();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    h.run();
    let a = h.state();
    assert!(a.work.doc.vectors.is_empty(), "{} shapes left", a.work.doc.vectors.len());
    assert!(a.work.doc.toolpaths.is_empty(), "{} toolpaths left", a.work.doc.toolpaths.len());
    assert!(a.work.doc.pieces().rows().is_empty());
}

#[test]
fn an_inch_job_shows_inches_and_places_inches() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    {
        let job = &mut h.state_mut().work.doc.job;
        job.units = Units::Inches;
        job.set_width(24.0);
        job.set_height(16.0);
        job.set_thickness(0.75);
    }
    h.run();
    click(&mut h, "Make");
    click(&mut h, "Mechanical Parts");
    click(&mut h, "Hole Pattern");
    // 120 mm wide, to the ten-thousandth of an inch.
    assert!(h.query_all_by_value("4.7244").count() > 0, "the width in inches");
    place(&mut h);
    let a = h.state();
    let plate = a.work.doc.vectors.iter().find(|v| v.id() == a.work.selection.shapes[0]).unwrap();
    let (lo, hi) = crate::geom::bbox(&plate.paths).unwrap();
    assert!((hi[0] - lo[0] - 120.0 / 25.4).abs() < 1e-6, "{} wide", hi[0] - lo[0]);
    assert!((hi[1] - lo[1] - 80.0 / 25.4).abs() < 1e-6, "{} tall", hi[1] - lo[1]);
}

#[test]
fn a_problem_greys_the_button() {
    let mut h = hole_pattern_open();
    {
        let makers = &mut h.state_mut().shape_windows.makers;
        makers.set_cutter(12.0);
        makers.set_value("hole", 8.0);
        // A fan's opening of 10: a cut-out the cutter of 12 can't go into.
        makers.set_value("pattern", 2.0);
        makers.set_value("fan_opening", 10.0);
    }
    h.run();
    let said = h.query_all_by_label_contains("narrower than the cutter").count();
    assert!(said > 0, "the problem is said");
    assert!(h.get_by_label("Place on the Sheet").accesskit_node().is_disabled());
    place(&mut h);
    assert!(h.state().work.doc.vectors.is_empty(), "nothing placed");
}

#[test]
fn the_box_tile_opens_the_box_window() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    click(&mut h, "Make");
    click(&mut h, "Boxes");
    click(&mut h, "Box");
    assert!(h.state().shape_windows.box_maker.is_some());
}

#[test]
fn the_boxes_family_lists_the_open_front_box_beside_the_box() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    click(&mut h, "Make");
    click(&mut h, "Boxes");
    assert!(h.query_by_label("Box").is_some());
    click(&mut h, "Open-Front Box");
    assert_eq!(h.state().shape_windows.makers.chosen().map(|m| m.key), Some("open_box"));
}

#[test]
fn only_the_settings_of_the_pattern_chosen_are_shown() {
    let mut h = hole_pattern_open();
    assert!(h.query_by_label("Columns").is_some());
    assert!(h.query_by_label("Fan opening").is_none());
    click(&mut h, "Fan");
    assert!(h.query_by_label("Fan opening").is_some());
    assert!(h.query_by_label("Columns").is_none());
    assert!(h.query_by_label("Hole diameter").is_some(), "the fan's screw holes");
}

#[test]
fn the_settings_stay_inside_the_width_of_a_model_row() {
    for left in [240.0, 272.0] {
        let mut h = harness();
        h.state_mut().layout.side_panels.choose(crate::ui::side_panels::PanelSide::Left, left);
        click(&mut h, "Start a new project");
        click(&mut h, "OK");
        click(&mut h, "Make");
        click(&mut h, "Storage");
        click(&mut h, "Compartment Tray");
        // The row is as wide as the tab's room; nothing of the settings goes past it.
        let edge = h.get_by_label("Compartment Tray").rect().right();
        for label in ["Width", "Compartments from front to back"] {
            let right = h.get_by_label(label).rect().right();
            assert!(right <= edge + 0.5, "{label} reaches {right}, past {edge}, in a panel of {left}");
        }
        let boxes: Vec<_> = h.query_all_by_role(egui::accesskit::Role::TextInput).collect();
        assert!(boxes.len() >= 5, "{} number boxes", boxes.len());
        for b in boxes {
            assert!(b.rect().right() <= edge + 0.5, "a box reaches {}, past {edge}, in a panel of {left}", b.rect().right());
        }
    }
}
