//! The Make tab: families in tiles and models in rows, a model set and seen, its pieces placed with their
//! toolpaths.

use super::*;
use crate::cam::toolpath::OpKind;
use crate::project::Units;

/// A new project in millimetres, 600 by 400, 18 thick, the Make tab open.
pub(super) fn make_tab_open() -> Harness<'static, App> {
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
    h
}

/// A new project in millimetres, 600 by 400, 18 thick, the Make tab open on the hole pattern.
fn hole_pattern_open() -> Harness<'static, App> {
    let mut h = make_tab_open();
    click(&mut h, "Mechanical Parts");
    click(&mut h, "Hole Pattern");
    h
}

/// The same, open on the open-front box, with a cutter of 6.
fn open_box_open() -> Harness<'static, App> {
    let mut h = make_tab_open();
    click(&mut h, "Boxes");
    click(&mut h, "Open-Front Box");
    h.state_mut().shape_windows.makers.set_cutter(6.0);
    h.run();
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
    for open in ["Boxes", "Storage", "On the Wall", "Mechanical Parts", "Home and Workshop", "Games"] {
        assert!(!h.get_by_label(open).accesskit_node().is_disabled(), "{open} opens");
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
fn the_wall_family_lists_its_models() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    click(&mut h, "Make");
    click(&mut h, "On the Wall");
    for name in ["Key Holder", "Wall Hook", "Chisel Holder", "Pliers Holder", "Wall Rack", "Wall Stairs", "Pegboard with Hooks", "Wall Bin"]
    {
        assert!(h.query_by_label(name).is_some(), "{name} is shown");
    }
    click(&mut h, "Key Holder");
    assert_eq!(h.state().shape_windows.makers.chosen().map(|m| m.key), Some("key_holder"));
}

#[test]
fn the_home_family_lists_its_models() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    click(&mut h, "Make");
    click(&mut h, "Home and Workshop");
    for name in ["Bird House", "Desk Sign", "Photo Frame", "Laptop Stand", "Phone Stand", "Ramp", "Drill Gauge", "Spool"] {
        assert!(h.query_by_label(name).is_some(), "{name} is shown");
    }
    click(&mut h, "Desk Sign");
    assert_eq!(h.state().shape_windows.makers.chosen().map(|m| m.key), Some("desk_sign"));
}

#[test]
fn the_mechanical_family_lists_its_models() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    click(&mut h, "Make");
    click(&mut h, "Mechanical Parts");
    let names = [
        "Hole Pattern",
        "Gear",
        "Toothed Pulley",
        "Scooped Knob",
        "Wavy Knob",
        "L Beam",
        "Z or U Beam",
        "Stepper Motor Mount",
        "Front Panel",
        "Panel in Parts",
    ];
    for name in names {
        assert!(h.query_by_label(name).is_some(), "{name} is shown");
    }
    click(&mut h, "Gear");
    assert_eq!(h.state().shape_windows.makers.chosen().map(|m| m.key), Some("gear"));
}

#[test]
fn the_games_family_lists_its_models() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    click(&mut h, "Make");
    click(&mut h, "Games");
    let names = ["Dice Tower", "Dice Box", "Block Puzzle Pieces", "Royal Game of Ur", "Jigsaw Puzzle"];
    for name in names {
        assert!(h.query_by_label(name).is_some(), "{name} is shown");
    }
    click(&mut h, "Jigsaw Puzzle");
    assert_eq!(h.state().shape_windows.makers.chosen().map(|m| m.key), Some("jigsaw"));
}

#[test]
fn the_boxes_family_lists_its_models() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    click(&mut h, "Make");
    click(&mut h, "Boxes");
    let names = [
        "Box with Angled Ends",
        "Polygonal Box",
        "Sliding-Lid Box",
        "Drawer and Case",
        "Stackable Crate",
        "Two-Part Box",
        "Half Box",
        "Box with Uneven Heights",
        "Electronics Box",
        "Notes Holder",
    ];
    for name in names {
        assert!(h.query_by_label(name).is_some(), "{name} is shown");
    }
    click(&mut h, "Drawer and Case");
    assert_eq!(h.state().shape_windows.makers.chosen().map(|m| m.key), Some("drawer"));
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
    // The form is under the family's rows: scrolled to before a pill of it is clicked.
    h.get_by_label("Fan").scroll_to_me();
    h.run_steps(8);
    click(&mut h, "Fan");
    assert!(h.query_by_label("Fan opening").is_some());
    assert!(h.query_by_label("Columns").is_none());
    assert!(h.query_by_label("Hole diameter").is_some(), "the fan's screw holes");
    assert!(h.query_by_label("Motor size").is_none());
    click(&mut h, "Motor");
    assert!(h.query_by_label("Motor size").is_some());
    assert!(h.query_by_label("Fan opening").is_none());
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

#[test]
fn a_model_row_carries_what_it_is_for_those_who_do_not_see_it_painted() {
    let mut h = make_tab_open();
    click(&mut h, "Storage");
    for key in ["compartment_tray", "divider_tray", "slanted_tray"] {
        let maker = crate::makers::find(key).unwrap();
        let row = h.get_by_label(maker.name);
        assert_eq!(row.value().as_deref(), Some(maker.about), "{key}");
    }
}

#[test]
fn a_jointed_model_shows_the_assembly_and_one_with_no_fingers_does_not() {
    let h = open_box_open();
    assert!(h.query_by_label("ASSEMBLY").is_some());
    assert!(h.query_by_label("Screw holes").is_some() && h.query_by_label("Finger width").is_some());
    let h = hole_pattern_open();
    assert!(h.query_by_label("ASSEMBLY").is_none());
    assert!(h.query_by_label("Screw holes").is_none());
}

#[test]
fn the_assembly_comes_under_the_settings_of_the_model_not_above_the_families() {
    let h = open_box_open();
    let assembly = h.get_by_label("ASSEMBLY").rect().top();
    let families = h.get_by_label("Boxes").rect().top();
    let list = h.get_by_label("Open-Front Box").rect().top();
    let settings = h.get_by_label("Width").rect().bottom();
    assert!(families < list && list < settings && settings <= assembly, "{families} {list} {settings} {assembly}");
}

/// The text of every number box.
fn box_values(h: &Harness<'_, App>) -> Vec<String> {
    let boxes = h.query_all_by_role(egui::accesskit::Role::TextInput);
    boxes.filter_map(|b| b.value()).collect()
}

#[test]
fn going_back_from_bolts_to_wood_screws_brings_back_their_hole() {
    let mut h = open_box_open();
    h.state_mut().shape_windows.makers.set_cutter(3.0);
    click(&mut h, "Screw holes");
    click(&mut h, "M4");
    assert!(box_values(&h).iter().any(|v| v == "4.5"), "{:?}", box_values(&h));
    click(&mut h, "Wood screws");
    let values = box_values(&h);
    assert!(values.iter().any(|v| v == "3.5") && !values.iter().any(|v| v == "4.5"), "{values:?}");
}

#[test]
fn only_the_models_with_walls_for_handles_offer_them() {
    let mut h = open_box_open();
    assert!(h.query_by_label("Hand hole").is_some());
    // The cabinet-like shelf unit has fingers, and no wall that takes a handle.
    click(&mut h, "Storage");
    h.get_by_label("Storage Shelf").scroll_to_me();
    h.run_steps(8);
    click(&mut h, "Storage Shelf");
    assert!(h.query_by_label("Screw holes").is_some());
    assert!(h.query_by_label("Hand hole").is_none());
}

#[test]
fn ticking_screw_holes_puts_drills_on_the_plate_when_placed() {
    let mut h = open_box_open();
    assert_eq!(h.state().shape_windows.makers.preview_holes(), 0);
    click(&mut h, "Screw holes");
    // Five fingers on the base, six on the back, two on each of the two sides.
    assert_eq!(h.state().shape_windows.makers.preview_holes(), 15);
    place(&mut h);
    let a = h.state();
    assert_eq!(drilled(a), 15);
    let drills: Vec<_> = a.work.doc.toolpaths.iter().filter(|t| t.op.kind == OpKind::Drill).collect();
    assert_eq!(drills.len(), 1);
    assert!((drills[0].op.tool.in_units(true).dia - 3.5).abs() < 1e-9);
}

#[test]
fn bolts_cut_slots_for_their_nuts_and_a_bolt_too_short_is_said() {
    let mut h = open_box_open();
    h.state_mut().shape_windows.makers.set_cutter(3.0);
    click(&mut h, "Screw holes");
    let before = h.state().shape_windows.makers.preview_holes();
    click(&mut h, "M4");
    assert_eq!(h.state().shape_windows.makers.preview_holes(), before, "the same holes");
    assert!(h.query_all_by_label_contains("narrower than the cutter").count() == 0, "a cutter of 3 goes into the slots");
    assert!(h.query_by_label("Bolt length").is_some());
    // The cutter of 6 doesn't go into a pocket 3.6 thick.
    h.state_mut().shape_windows.makers.set_cutter(6.0);
    h.run();
    assert!(h.query_all_by_label_contains("The slots for the bolts and nuts").count() > 0);
    assert!(h.get_by_label("Place on the Sheet").accesskit_node().is_disabled());
}

#[test]
fn a_hand_hole_is_cut_in_the_two_sides() {
    let mut h = open_box_open();
    click(&mut h, "Hand hole");
    assert_eq!(h.state().shape_windows.makers.preview_holes(), 2);
    click(&mut h, "Raised handle");
    assert_eq!(h.state().shape_windows.makers.preview_holes(), 2);
    click(&mut h, "Finger notch");
    assert_eq!(h.state().shape_windows.makers.preview_holes(), 0);
    click(&mut h, "No handle");
    assert_eq!(h.state().shape_windows.makers.preview_holes(), 0);
}

#[test]
fn the_assembly_is_remembered_from_one_model_to_another() {
    let mut h = open_box_open();
    click(&mut h, "Screw holes");
    click(&mut h, "Storage");
    click(&mut h, "Slanted Tray");
    let ticked = h.get_by_label("Screw holes").accesskit_node().toggled();
    assert_eq!(ticked, Some(egui::accesskit::Toggled::True));
    assert!(h.state().shape_windows.makers.preview_holes() > 0);
    // The model's pictures in the list stay as they were, glued.
    click(&mut h, "Mechanical Parts");
    click(&mut h, "Hole Pattern");
    assert_eq!(h.state().shape_windows.makers.preview_holes(), 12, "no screws on a model with no fingers");
}

#[test]
fn only_the_models_that_can_stack_offer_it_and_ticking_it_puts_feet_under_the_walls() {
    let mut h = open_box_open();
    assert!(h.query_by_label("Stackable").is_some());
    let height_of = |h: &Harness<'static, App>, name: &str| {
        h.state().shape_windows.makers.preview_pieces().into_iter().find(|(n, _)| *n == name).map(|(_, size)| size[1])
    };
    assert_eq!(height_of(&h, "Back"), Some(100.0));
    click(&mut h, "Stackable");
    // The feet are half a board deep, below the floor line.
    assert_eq!(height_of(&h, "Back"), Some(109.0));
    click(&mut h, "Storage");
    h.get_by_label("Storage Shelf").scroll_to_me();
    h.run_steps(8);
    click(&mut h, "Storage Shelf");
    assert!(h.query_by_label("Screw holes").is_some());
    assert!(h.query_by_label("Stackable").is_none());
}

#[test]
fn splitting_starts_at_the_sheets_longer_side_and_cuts_the_long_pieces_into_parts() {
    let mut h = open_box_open();
    click(&mut h, "Storage");
    h.get_by_label("Storage Shelf").scroll_to_me();
    h.run_steps(8);
    click(&mut h, "Storage Shelf");
    h.state_mut().shape_windows.makers.set_value("width", 900.0);
    h.run();
    let names = |h: &Harness<'static, App>| -> Vec<&'static str> {
        h.state().shape_windows.makers.preview_pieces().into_iter().map(|(n, _)| n).collect()
    };
    assert!(!names(&h).iter().any(|n| n.contains(" part ")));
    h.get_by_label("Split pieces longer than").scroll_to_me();
    h.run_steps(8);
    click(&mut h, "Split pieces longer than");
    // The sheet is 600 by 400.
    assert_eq!(h.state().shape_windows.makers.split_length_mm(), 600.0);
    assert!(names(&h).contains(&"Floor part 1/2"), "{:?}", names(&h));
    h.get_by_label("Split pieces longer than").scroll_to_me();
    h.run_steps(8);
    click(&mut h, "Split pieces longer than");
    assert!(!names(&h).iter().any(|n| n.contains(" part ")));
}
