//! Menus, toolbars, panels and the look.

use super::*;

#[test]
fn view_tools_stay_clear_of_the_right_panel_in_a_narrow_window() {
    let mut h = Harness::builder()
        .with_size(vec2(943.0, 700.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, app: &mut App| app.frame(ui), App::for_tests());
    crate::ui::setup_style(&h.ctx);
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().machining.right_open = true;
    h.run();
    let last = h.get_by_label("Tile Windows Horizontal").rect();
    assert!(last.right() <= 943.0 - 282.0, "the last tool ends at {}", last.right());
    click(&mut h, "Grid settings");
    click(&mut h, "Show Grid");
    assert!(h.state().drawing.view2d.grid);
}

#[test]
fn the_job_icon_opens_the_same_form_and_cancel_goes_all_the_way_back() {
    let mut h = job_with_square([5.0, 5.0]);
    let steps = h.state().work.undo.len();
    click(&mut h, "Stock & origin...");
    h.state_mut().work.doc.job.set_width(30.0);
    // Asking again while it is open must not forget where it started.
    h.state_mut().open_job_setup();
    h.run();
    click(&mut h, "Cancel");
    assert_eq!(h.state().work.doc.job.width(), 10.0);
    assert_eq!(h.state().work.undo.len(), steps, "nothing changed, nothing to undo");
    click(&mut h, "Stock & origin...");
    click(&mut h, "OK");
    assert_eq!(h.state().work.undo.len(), steps, "OK with no change adds no undo step");
}

#[test]
fn the_new_toolpath_icons_open_their_forms() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().machining.right_open = true;
    h.run();
    click(&mut h, "Fluting toolpath");
    assert!(matches!(&h.state().machining.right, RightMode::Op { op, .. } if op.kind == crate::cam::toolpath::OpKind::Flute));
    h.state_mut().machining.right = RightMode::List;
    h.run();
    click(&mut h, "Chamfer toolpath");
    assert!(matches!(&h.state().machining.right, RightMode::Op { op, .. } if op.kind == crate::cam::toolpath::OpKind::Chamfer));
}

#[test]
fn the_form_windows_hold_still_once_open() {
    let mut h = job_with_square([5.0, 5.0]);
    let thick = h.state().work.doc.job.thickness();
    profile_on(&mut h, thick + 0.1);
    let place = |h: &Harness<'static, App>, label: &str| h.get_by_label(label).rect();
    // The button is at the foot of the form, below the fold.
    scroll_down_form(&mut h);
    click(&mut h, "Pick by kind...");
    let first = place(&h, "Open Vectors");
    h.run();
    h.run();
    assert_eq!(first, place(&h, "Open Vectors"));
    h.get_all_by_label("Close").last().unwrap().click();
    h.run();
    click(&mut h, "Change passes...");
    let first = place(&h, "Clear All Passes");
    h.run();
    h.run();
    assert_eq!(first, place(&h, "Clear All Passes"));
}

#[test]
fn the_zero_is_also_in_the_edit_menu() {
    let mut h = job_with_square([5.0, 5.0]);
    click(&mut h, "Edit");
    click(&mut h, "Move X/Y Zero...");
    assert!(matches!(&h.state().drawing.in_hand.form, LeftForm::Xform(f) if f.kind == Xform::Move && f.zero_only));
    h.get_by_label("Zero to Anchor");
}

#[test]
fn a_panel_section_folds_away_and_comes_back() {
    let mut h = job_with_square([5.0, 5.0]);
    assert!(h.query_by_label("Draw circle").is_some());
    click(&mut h, "Shapes");
    assert!(h.query_by_label("Draw circle").is_none(), "its tools are hidden");
    assert!(h.query_by_label("Smart dimension").is_some(), "the others stay");
    click(&mut h, "Shapes");
    assert!(h.query_by_label("Draw circle").is_some());
}

#[test]
fn the_look_stays_dark_on_a_computer_set_to_light() {
    let ctx = egui::Context::default();
    ctx.set_theme(egui::ThemePreference::Light);
    crate::ui::setup_style(&ctx);
    assert_eq!(ctx.options(|o| o.theme_preference), egui::ThemePreference::Dark);
    assert_eq!(ctx.global_style().visuals.panel_fill, crate::ui::theme::PANEL());
    assert!(ctx.global_style().visuals.dark_mode);
}

#[test]
fn the_menus_have_all_their_entries() {
    let mut h = job_with_square([1.0, 1.0]);
    for (menu, entries) in [
        ("File", &["Close", "Increment and Save", "Import", "Export", "Recent Files", "Print..."][..]),
        ("Edit", &["Selection", "Align Selected Objects", "Join Vectors", "Smooth Shapes...", "Snap Options", "Preferences..."][..]),
        ("Model", &["Create Component", "Export as STL", "Sculpt Visible Model", "Selected Component Properties"][..]),
        ("Toolpaths", &["Toolpath Drawing", "Preview Simulation Quality", "Templates", "Install Post Processor...", "CNC Machines..."][..]),
        ("View", &["Guide Lines", "Refresh 2D View", "Draw Origin", "Save Shaded Image"][..]),
        ("Help", &["Keyboard Shortcuts", "Help Contents", "About"][..]),
    ] {
        h.get_all_by_role_and_label(egui::accesskit::Role::Button, menu).next().unwrap().click();
        h.run();
        for entry in entries {
            h.get_by_label(entry);
        }
        h.key_press(egui::Key::Escape);
        h.run();
    }
}

/// A window lower than a menu, as on a small screen or one scaled up: the wheel brings its last entries into reach.
#[test]
fn a_menu_taller_than_the_window_scrolls() {
    let tall = 480.0;
    let mut h = Harness::builder()
        .with_size(vec2(1200.0, tall))
        .with_accessibility_check(false)
        .build_ui_state(|ui, app: &mut App| app.frame(ui), App::for_tests());
    crate::ui::setup_style(&h.ctx);
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.get_all_by_role_and_label(egui::accesskit::Role::Button, "Toolpaths").next().unwrap().click();
    h.run();
    let first = h.get_by_label("Profile...").rect();
    assert!(h.get_by_label("Save Toolpaths...").rect().bottom() > tall, "the menu is taller than the window");
    h.hover_at(first.center());
    for _ in 0..12 {
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -120.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Default::default(),
        });
        h.run_steps(8);
    }
    let last = h.get_by_label("Save Toolpaths...").rect();
    assert!(last.bottom() <= tall, "the last entry ends at {} in a window {tall} high", last.bottom());
    h.get_by_label("Save Toolpaths...").click();
    h.run();
    assert!(matches!(h.state().machining.right, RightMode::Save));
}

#[test]
fn the_icon_is_a_rounded_square_with_clear_corners() {
    let icon = crate::icon();
    assert_eq!((icon.width, icon.height), (512, 512));
    assert!(image::load_from_memory(include_bytes!("../../../../release/burin-light.png")).is_ok(), "the light logo reads");
    let alpha = |x: u32, y: u32| icon.rgba[((y * icon.width + x) * 4 + 3) as usize];
    assert_eq!(alpha(0, 0), 0, "the corner is clear");
    assert_eq!(alpha(256, 256), 255, "the middle is solid");
    // The first screen makes its small copy without trouble.
    let mut h = harness();
    h.run();
    assert!(h.state().files.start_logo.is_some());
}

#[test]
fn help_contents_opens_its_pages_and_the_light_settings_can_be_switched() {
    let mut h = job_with_square([1.0, 1.0]);
    h.get_all_by_role_and_label(egui::accesskit::Role::Button, "Help").next().unwrap().click();
    h.run();
    h.get_by_label("Help Contents").click();
    h.run();
    assert!(h.state().help.open);
    h.get_by_label("Saving for the Machine").click();
    h.run();
    assert_eq!(h.state().help.page, 5);
    assert!(h.query_by_label_contains("Start Again From a Cut writes a file").is_some(), "the page's text shows");

    assert!(!h.state().layout.shown.shadows && !h.state().layout.shown.light_follows_viewer, "both off at the start");
    h.get_all_by_role_and_label(egui::accesskit::Role::Button, "View").next().unwrap().click();
    h.run();
    h.get_by_label("Use Shadow Shading").click();
    h.run();
    if h.query_by_label("Light Follows Viewer").is_none() {
        h.get_all_by_role_and_label(egui::accesskit::Role::Button, "View").next().unwrap().click();
        h.run();
    }
    h.get_by_label("Light Follows Viewer").click();
    h.run();
    assert!(h.state().layout.shown.shadows && h.state().layout.shown.light_follows_viewer);
}

/// The view toolbar's last two buttons are Tile Windows Vertical and Horizontal.
#[test]
fn toolbar_tiles_the_views() {
    let mut h = job_with_square([5.0, 5.0]);
    h.run();
    click(&mut h, "Tile Windows Vertical");
    assert_eq!(h.state().layout.tiled, Some(Tiling::SideBySide));
    click(&mut h, "Tile Windows Horizontal");
    assert_eq!(h.state().layout.tiled, Some(Tiling::Stacked));
    click(&mut h, "Tile Windows Horizontal");
    assert_eq!(h.state().layout.tiled, None);
}

/// In a narrow window the two-sided buttons stay inside the view's toolbar.
#[test]
fn two_sided_buttons_fit_a_narrow_window() {
    let mut h = Harness::builder()
        .with_size(vec2(943.0, 700.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, app: &mut App| app.frame(ui), App::for_tests());
    crate::ui::setup_style(&h.ctx);
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().machining.right_open = true;
    h.state_mut().work.doc.job.two_sided = true;
    h.run();
    h.run();
    for name in ["Change flip direction", "Toggle Top / Bottom Side"] {
        let r = h.get_by_label(name).rect();
        assert!(r.right() <= 943.0 - 282.0, "{name} ends at {}", r.right());
    }
    click(&mut h, "Toggle Top / Bottom Side");
    assert_eq!(h.state().work.doc.active_face, 1);
}

/// Two workspaces, as Affinity's personas: Design shows the drawing panel alone, Machining the
/// toolpath panel alone. The buttons switch, and opening something of the other side goes there.
#[test]
fn design_and_machining_workspaces_switch() {
    let mut h = harness();
    h.state_mut().layout.persona = crate::ui::app::Persona::Design;
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let shown = |h: &Harness<'static, App>, label: &str| h.query_by_label(label).is_some();
    assert!(shown(&h, "Draw circle") || shown(&h, "Shapes"), "the drawing panel");
    assert!(!shown(&h, "Pocket toolpath"), "no toolpath panel in Design");
    click(&mut h, "Machining");
    assert_eq!(h.state().layout.persona, crate::ui::app::Persona::Machining);
    assert!(shown(&h, "Pocket toolpath"), "the toolpath panel");
    assert!(!shown(&h, "Shapes"), "no drawing panel in Machining");
    // A toolpath form stays in Machining; back to Design with its button.
    click(&mut h, "Pocket toolpath");
    assert!(matches!(h.state().machining.right, RightMode::Op { .. }));
    assert_eq!(h.state().layout.persona, crate::ui::app::Persona::Machining);
    click(&mut h, "Design");
    assert_eq!(h.state().layout.persona, crate::ui::app::Persona::Design, "the button wins over the open form");
    h.run();
    assert_eq!(h.state().layout.persona, crate::ui::app::Persona::Design, "and stays");
    // Opening the preview goes to Machining by itself.
    h.state_mut().machining.right = RightMode::Preview;
    h.run();
    assert_eq!(h.state().layout.persona, crate::ui::app::Persona::Machining);
    // Opening the job's setup goes back to Design.
    h.state_mut().open_job_setup();
    h.run();
    assert_eq!(h.state().layout.persona, crate::ui::app::Persona::Design);
}

/// A right click on a shape picks it and opens a menu of what it can do, each with its key:
/// copying then pasting from that menu makes a second shape, as Ctrl+C and Ctrl+V do.
#[test]
fn a_right_click_opens_a_menu_of_what_the_shape_can_do() {
    let mut h = job_with_square([5.0, 5.0]);
    let other =
        h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([12.0, 5.0], 2.0, 2.0, 0.0))], Prim::Free);
    h.run();
    // On the other square: it becomes the one chosen.
    let at = h.state().drawing.view2d.camera.to_screen([13.0, 5.0]);
    right_click_at(&mut h, at);
    assert_eq!(h.state().work.selection.shapes, [other], "the shape under the pointer is picked");
    // The toolbar has a Copy button too: the menu's is drawn last, on top.
    h.get_all_by_label("Copy").last().unwrap().click();
    h.run();
    h.run();
    assert_eq!(h.state().clipboard.held(), 1, "copied from the menu");
    right_click_at(&mut h, at);
    h.get_all_by_label("Paste").last().unwrap().click();
    h.run();
    h.run();
    assert_eq!(h.state().work.doc.vectors.len(), 3, "pasted from the menu");
}

/// The person's ask: the right-click menu puts the chosen shape on another layer, and one undo
/// puts it back.
#[test]
fn the_right_click_menu_moves_the_shape_to_another_layer() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().work.doc.layers.push(crate::project::Layer::named("Holes"));
    h.run();
    let at = h.state().drawing.view2d.camera.to_screen([6.0, 5.0]);
    right_click_at(&mut h, at);
    h.get_all_by_label("Move to Layer").last().unwrap().hover();
    h.run();
    h.run();
    h.get_all_by_label("Holes").last().unwrap().click();
    h.run();
    h.run();
    assert_eq!(h.state().work.doc.vectors[0].layer, 1, "on the layer picked");
    click(&mut h, "Undo");
    assert_eq!(h.state().work.doc.vectors[0].layer, 0, "one undo puts it back");
}

/// The person's requests: the rules in one menu with the sketch tools, and the rotation centre on
/// the selected shape's card, kept when asked and put back in the middle with a button.
#[test]
fn rules_menu_and_the_rotation_centre_on_the_card() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().layout.left_tab = crate::ui::app::LeftTab::Drawing;
    h.run();
    // The rules, in one menu.
    click(&mut h, "Rules");
    click(&mut h, crate::project::constraints::Kind::Parallel.name());
    assert!(matches!(&h.state().drawing.in_hand.form, LeftForm::Xform(f) if f.kind == crate::ui::app::Xform::Constraints));
    h.key_press(egui::Key::Escape);
    h.run();
    // The card shows the rotation centre, in the middle to begin with.
    let id = h.state().work.doc.vectors[0].id();
    h.state_mut().work.selection.shapes = vec![id];
    h.run();
    h.get_by_label("Rotation centre");
    let middle = h.state().work.rotation_centre().unwrap();
    // Moved: the card says so.
    h.state_mut().work.selection.set_rotation_centre(Some([middle[0] + 1.0, middle[1]]));
    h.state_mut().work.selection.keep_rotate_centre = true;
    h.run();
    h.get_by_label("Rotation centre (moved)");
    // Another shape has its own centre, in its own middle; back on the first, its centre is still there.
    let other =
        h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([2.0, 2.0], 1.0, 1.0, 0.0))], Prim::Free);
    h.state_mut().work.selection.shapes = vec![other];
    h.run();
    let c = h.state().work.rotation_centre().unwrap();
    assert!((c[0] - 2.0).abs() < 1e-9 && (c[1] - 2.0).abs() < 1e-9, "{c:?}");
    // The person's bug: a centre set on one shape, then reset on another, is kept on the first.
    h.state_mut().work.selection.set_rotation_centre(Some([2.5, 2.5]));
    click(&mut h, "To the middle");
    h.state_mut().work.selection.shapes = vec![id];
    assert_eq!(h.state().work.rotation_centre(), Some([middle[0] + 1.0, middle[1]]), "the first keeps its own");
    // Moving the shape takes its centre along.
    h.state_mut().work.translate_selected(3.0, 0.0);
    assert_eq!(h.state().work.rotation_centre(), Some([middle[0] + 4.0, middle[1]]));
    // Put back in the middle with the button.
    h.run();
    click(&mut h, "To the middle");
    let (lo, hi) = box_of(&h, id);
    assert_eq!(h.state().work.rotation_centre(), Some([(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0]));
}

#[test]
fn a_layer_is_dragged_by_its_dots_in_the_list() {
    let (mut h, _) = job_with_shape(Prim::Rect { c: [5.0, 4.0], w: 6.0, h: 4.0, corner: 0.0 });
    for name in ["Second", "Third"] {
        h.state_mut().work.doc.layers.push(crate::project::Layer::named(name));
    }
    h.state_mut().drawing.in_hand.form = LeftForm::None;
    h.state_mut().layout.left_tab = crate::ui::app::LeftTab::Layers;
    h.run();
    let grip = |h: &Harness<'static, App>, n: usize| h.get_by_label(&format!("Move layer {n}")).rect().center();
    let (from, to) = (grip(&h, 1), grip(&h, 3));
    drag(&mut h, from, to + vec2(0.0, 6.0));
    let names: Vec<&str> = h.state().work.doc.layers.iter().skip(1).map(|l| l.name.as_str()).collect();
    assert_eq!(names[0], "Third");
    assert_eq!(h.state().work.doc.vectors[0].layer, 2, "its shapes go with it");
}

#[test]
fn lists_are_as_tall_as_the_window_allows() {
    let mut h = harness();
    h.run();
    let tall = h.ctx.global_style().spacing.combo_height;
    assert!(tall > 600.0, "{tall}");
    h.set_size(vec2(1200.0, 600.0));
    h.run();
    let tall = h.ctx.global_style().spacing.combo_height;
    assert!((300.0..=360.0).contains(&tall), "{tall}");
}

/// The person's order for the strip of icons in Machining: the machines come before their files.
#[test]
fn the_machines_come_before_the_machine_files_in_the_strip() {
    let mut h = harness();
    h.state_mut().layout.persona = crate::ui::app::Persona::Machining;
    click(&mut h, "Start a new project");
    h.state_mut().set_persona(crate::ui::app::Persona::Machining);
    h.run();
    h.state_mut().set_persona(crate::ui::app::Persona::Machining);
    h.run();
    let down = |h: &Harness<'static, App>, label: &str| h.get_by_label(label).rect().top();
    let tops = ["Toolpath list", "Toolpath preview", "CNC machines", "Machine files"].map(|l| down(&h, l));
    assert!(tops.is_sorted(), "{tops:?}");
    click(&mut h, "Machine files");
    assert!(matches!(h.state().machining.right, RightMode::Save));
    h.get_by_label("Toolpath list");
    let machines = h.get_all_by_label("CNC machines").next().unwrap().rect().center();
    click_at(&mut h, machines);
    assert!(matches!(h.state().machining.right, RightMode::Machines));
}

/// Showing the rules and dimensions is with the other things shown, above the drawing, and no
/// longer among the drawing tools.
#[test]
fn the_rules_are_shown_or_hidden_from_the_bar_above_the_drawing() {
    let mut h = job_with_square([5.0, 5.0]);
    let toggle = h.get_by_label("Show the drawing constraints").rect();
    let beside = h.get_by_label("Show toolpaths").rect();
    assert!(toggle.left() >= beside.right() - 1.0 && toggle.left() - beside.right() < 20.0, "{beside:?} then {toggle:?}");
    assert_eq!(toggle.center().y, beside.center().y);
    assert!(h.state().drawing.rules.shown);
    click(&mut h, "Show the drawing constraints");
    assert!(!h.state().drawing.rules.shown);
    click(&mut h, "What's shown");
    click(&mut h, "Dimensions and rules");
    assert!(h.state().drawing.rules.shown);
}
