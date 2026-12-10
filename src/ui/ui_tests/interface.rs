//! The interface itself: menus, keys, panels, languages and the look.

use super::*;

#[test]
fn view_tools_stay_clear_of_the_right_panel_in_a_narrow_window() {
    let mut h = Harness::builder()
        .with_size(vec2(943.0, 700.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, app: &mut App| app.frame(ui), App::default());
    crate::ui::setup_style(&h.ctx);
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().right_open = true;
    h.run();
    let last = h.get_by_label("Tile Windows Horizontal").rect();
    assert!(last.right() <= 943.0 - 282.0, "the last tool ends at {}", last.right());
    click(&mut h, "Show grid");
    assert!(h.state().view2d.grid);
}

#[test]
fn the_job_icon_opens_the_same_form_and_cancel_goes_all_the_way_back() {
    let mut h = job_with_square([5.0, 5.0]);
    let steps = h.state().undo.len();
    click(&mut h, "Stock & origin...");
    h.state_mut().doc.job.width = 30.0;
    // Asking again while it is open must not forget where it started.
    h.state_mut().open_job_setup();
    h.run();
    click(&mut h, "Cancel");
    assert_eq!(h.state().doc.job.width, 10.0);
    assert_eq!(h.state().undo.len(), steps, "nothing changed, nothing to undo");
    click(&mut h, "Stock & origin...");
    click(&mut h, "OK");
    assert_eq!(h.state().undo.len(), steps, "OK with no change adds no undo step");
}

#[test]
fn the_new_toolpath_icons_open_their_forms() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().right_open = true;
    h.run();
    click(&mut h, "Fluting toolpath");
    assert!(matches!(&h.state().right, RightMode::Op { op, .. } if op.kind == crate::cam::toolpath::OpKind::Flute));
    h.state_mut().right = RightMode::List;
    h.run();
    click(&mut h, "Chamfer toolpath");
    assert!(matches!(&h.state().right, RightMode::Op { op, .. } if op.kind == crate::cam::toolpath::OpKind::Chamfer));
}

#[test]
fn the_form_windows_hold_still_once_open() {
    let mut h = job_with_square([5.0, 5.0]);
    let thick = h.state().doc.job.thickness;
    profile_on(&mut h, thick + 0.1);
    let place = |h: &Harness<'static, App>, label: &str| h.get_by_label(label).rect();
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
    assert!(matches!(&h.state().left, LeftForm::Xform(f) if f.kind == Xform::Move && f.zero_only));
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
fn the_keys_can_be_changed_from_the_preferences() {
    use crate::ui::keys::Action;
    let mut h = job_with_square([5.0, 5.0]);
    let id = h.state().doc.vectors[0].id;
    h.state_mut().prefs.open = true;
    h.run();

    // Press a new key for Delete.
    h.state_mut().prefs.waiting = Some(Action::Delete);
    h.run();
    h.key_press(egui::Key::K);
    h.run();
    assert_eq!(h.state().prefs.waiting, None);
    assert_eq!(h.state().keys.text(Action::Delete), "K");

    // A key that's taken is refused and it says by what, and the list keeps waiting.
    h.state_mut().prefs.waiting = Some(Action::Delete);
    h.run();
    h.key_press(egui::Key::G);
    h.run();
    assert!(h.state().prefs.note.contains("Group"), "{}", h.state().prefs.note);
    assert_eq!(h.state().keys.text(Action::Delete), "K");
    assert_eq!(h.state().prefs.waiting, Some(Action::Delete));

    // So is one with a use of its own, and Escape gives up.
    h.key_press(egui::Key::Space);
    h.run();
    assert!(h.state().prefs.note.contains("own use"), "{}", h.state().prefs.note);
    h.key_press(egui::Key::Escape);
    h.run();
    assert_eq!(h.state().prefs.waiting, None);
    assert_eq!(h.state().keys.text(Action::Delete), "K");

    // While the window is open, keys do nothing to the drawing.
    h.key_press(egui::Key::K);
    h.run();
    assert_eq!(h.state().doc.vectors.len(), 1);

    // Afterwards the new key works, and the old one doesn't.
    h.state_mut().prefs.open = false;
    h.state_mut().selected = vec![id];
    h.run();
    h.key_press(egui::Key::Delete);
    h.run();
    assert_eq!(h.state().doc.vectors.len(), 1, "that's not the key any more");
    h.key_press(egui::Key::K);
    h.run();
    assert!(h.state().doc.vectors.is_empty());

    // The second Delete key is still there until it's removed too, and the defaults come back.
    h.state_mut().prefs.open = true;
    h.run();
    click(&mut h, "Restore Default Keys");
    assert_eq!(h.state().keys, crate::ui::keys::Keys::default());
}

#[test]
fn a_key_can_be_chosen_by_clicking_its_button() {
    use crate::ui::keys::Action;
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().prefs.open = true;
    h.run();
    click(&mut h, "Ctrl+S");
    assert_eq!(h.state().prefs.waiting, Some(Action::Save));
    h.key_press_modifiers(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::K);
    h.run();
    assert_eq!(h.state().keys.text(Action::Save), "Ctrl+Shift+K");
}

#[test]
fn the_language_changes_at_once_from_the_preferences() {
    let _english_again = InFrench::start();
    crate::set_language(crate::i18n::Lang::English);
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().prefs.open = true;
    h.run();
    h.get_by_label("Language");
    click(&mut h, "Français");
    h.run();
    assert_eq!(crate::i18n::language(), crate::i18n::Lang::French);
    h.get_by_label("Langue");
    h.get_by_label("Raccourcis clavier");
    click(&mut h, "English");
    h.run();
    h.get_by_label("Language");
}

#[test]
fn the_interface_can_be_used_in_french() {
    let _french = InFrench::start();
    let mut h = harness();
    click(&mut h, "Commencer un projet");
    h.get_by_label("Une face");
    click(&mut h, "OK");
    let id = h
        .state_mut()
        .doc
        .add_vector(vec![crate::geom::Path::closed(crate::geom::rect([5.0, 5.0], 2.0, 2.0, 0.0))], crate::ui::app::Prim::Free);
    h.state_mut().selected = vec![id];
    h.run();
    h.get_by_label("Modifier les formes");
    h.get_by_label("Créer une pièce");
    assert_eq!(h.state().doc.layers[0].name, "Calque 1");
    // A message with something filled in.
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::ArrowRight);
    h.run();
    assert!(h.state().status.starts_with("Sélection déplacée de"), "{}", h.state().status);
    assert!(!h.state().status.contains("Moved"));
    // The saved quality isn't translated, only what's shown of it.
    assert_eq!(h.state().surface.quality.name(), crate::ui::app::Quality3d::Balanced.name());
}

#[test]
fn files_for_the_machine_are_the_same_in_either_language() {
    let mut a = App::default();
    a.load_sample();
    let english = a.gcode_text(None).unwrap();
    let _french = InFrench::start();
    assert_eq!(a.gcode_text(None).unwrap(), english);
}

#[test]
fn french_wordings_stay_inside_their_panels() {
    let mut too_wide = Vec::new();
    for state in [
        "smooth",
        "spelling",
        "turnedbox",
        "replacebelow",
        "modelimport",
        "picturehandles",
        "boardpicture",
        "modeltrim",
        "textfit",
        "fonts",
        "variables",
        "printsetup",
        "help",
        "shadows",
        "checks",
        "drawmoves",
        "backups",
        "feedback",
        "crashes",
        "merge",
        "rotate",
        "support",
        "missinglayers",
        "pieces",
        "savepiece",
        "3d",
        "align",
        "array",
        "board",
        "boardalert",
        "boardmaterial",
        "carved",
        "chamfer",
        "circle",
        "clipart",
        "corners",
        "cut",
        "distort",
        "distorted",
        "drawing",
        "drill",
        "editcircle",
        "engrave",
        "finish",
        "flute",
        "grid",
        "grid3d",
        "grouped",
        "handles",
        "dimension-handles",
        "shape-handles",
        "draw-in-3d",
        "model-levels",
        "text-on-curve",
        "nestfill",
        "job",
        "layers",
        "leads",
        "lines",
        "material",
        "material-changed",
        "millimetres",
        "model",
        "modeling",
        "move",
        "order",
        "origin",
        "origin_set",
        "passes",
        "paths2d",
        "piece",
        "pocket",
        "posts",
        "preferences",
        "profile",
        "progress",
        "ramp",
        "relief",
        "relief3d",
        "rough",
        "rules",
        "save",
        "selector",
        "sharp3d",
        "sharp3dfar",
        "similar",
        "sketch",
        "startat",
        "sweep",
        "tabs",
        "tabs-before",
        "tee_after",
        "tee_before",
        "through",
        "toodeep",
        "toolrates",
        "tools",
        "trace",
        "traced",
        "trim_after",
        "trim_before",
        "unsaved",
        "vcarve",
        "zero",
    ] {
        let english = out_of_place(state).len();
        let french = {
            let _french = InFrench::start();
            out_of_place(state)
        };
        if french.len() > english {
            too_wide.extend(french);
        }
    }
    assert!(too_wide.is_empty(), "{}", too_wide.join("\n"));
}

#[test]
fn the_first_keys_open_the_tools_and_views() {
    use crate::ui::app::{LeftTab, Tool2};
    use egui::{Key, Modifiers};
    let mut h = job_with_square([1.0, 1.0]);
    let id = h.state().doc.vectors[0].id;
    let form = |h: &Harness<'static, App>| match &h.state().left {
        LeftForm::Xform(f) => Some(f.kind),
        _ => None,
    };
    for (key, kind) in
        [(Key::M, Xform::Move), (Key::T, Xform::Scale), (Key::R, Xform::Rotate), (Key::J, Xform::Join), (Key::F10, Xform::Align)]
    {
        h.key_press(key);
        h.run();
        assert_eq!(form(&h), Some(kind), "{key:?}");
    }
    h.key_press(Key::Escape);
    h.run();
    h.state_mut().selected = vec![id];
    h.run();

    // F9 puts the selection in the middle of the material.
    h.key_press(Key::F9);
    h.run();
    let (lo, hi) = crate::geom::bbox(&h.state().doc.vectors[0].paths).unwrap();
    let job = h.state().doc.job.clone();
    assert!((lo[0] + hi[0] - job.width).abs() < 1e-9 && (lo[1] + hi[1] - job.height).abs() < 1e-9);

    // N goes to editing points and back.
    h.key_press(Key::N);
    h.run();
    assert!(h.state().tool == Tool2::Nodes);
    h.key_press(Key::N);
    h.run();
    assert!(h.state().tool == Tool2::Select);

    // The tabs and views.
    h.key_press_modifiers(Modifiers::COMMAND, Key::L);
    h.run();
    assert!(h.state().left_tab == LeftTab::Layers);
    h.key_press(Key::F8);
    h.run();
    assert!(h.state().left_tab == LeftTab::Modeling);
    h.key_press_modifiers(Modifiers::COMMAND, Key::D);
    h.run();
    assert!(h.state().left_tab == LeftTab::Drawing);
    h.key_press(Key::F3);
    h.run();
    assert!(h.state().view3d);
    h.key_press(Key::F2);
    h.run();
    assert!(!h.state().view3d);
    let open = h.state().left_open;
    h.key_press(Key::F11);
    h.run();
    assert_ne!(h.state().left_open, open);
}

#[test]
fn letters_start_the_drawing_tools() {
    use crate::ui::app::{DrawKind, LeftForm};
    let mut h = job_with_square([1.0, 1.0]);
    for (key, kind) in [
        (egui::Key::L, DrawKind::Polyline),
        (egui::Key::C, DrawKind::Circle),
        (egui::Key::E, DrawKind::Ellipse),
        (egui::Key::Q, DrawKind::Rect),
        (egui::Key::P, DrawKind::Polygon),
        (egui::Key::I, DrawKind::Star),
        (egui::Key::A, DrawKind::Arc),
        (egui::Key::B, DrawKind::Curve),
        (egui::Key::S, DrawKind::Spiral),
        (egui::Key::X, DrawKind::Text),
    ] {
        h.key_press(key);
        h.run();
        assert!(matches!(&h.state().left, LeftForm::Draw(f) if f.kind == kind), "{key:?}");
    }
    // With Ctrl, they stay what they were: Ctrl+A selects everything, and doesn't draw an arc.
    h.key_press(egui::Key::Escape);
    h.run();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run();
    assert!(matches!(h.state().left, LeftForm::None));
    assert_eq!(h.state().selected.len(), h.state().doc.vectors.len());
}

#[test]
fn the_menus_have_all_their_entries() {
    let mut h = job_with_square([1.0, 1.0]);
    for (menu, entries) in [
        ("File", &["Close", "Increment and Save", "Import", "Export", "Recent Files", "Print..."][..]),
        ("Edit", &["Selection", "Align Selected Objects", "Join Vectors", "Curve Fit Vectors", "Snap Options", "Preferences..."][..]),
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

#[test]
fn the_icon_is_a_rounded_square_with_clear_corners() {
    let icon = crate::icon();
    assert_eq!((icon.width, icon.height), (512, 512));
    let alpha = |x: u32, y: u32| icon.rgba[((y * icon.width + x) * 4 + 3) as usize];
    assert_eq!(alpha(0, 0), 0, "the corner is clear");
    assert_eq!(alpha(256, 256), 255, "the middle is solid");
    // The first screen makes its small copy without trouble.
    let mut h = harness();
    h.run();
    assert!(h.state().start_logo.is_some());
}

#[test]
fn help_contents_opens_its_pages_and_the_light_settings_can_be_switched() {
    let mut h = job_with_square([1.0, 1.0]);
    h.get_all_by_role_and_label(egui::accesskit::Role::Button, "Help").next().unwrap().click();
    h.run();
    h.get_by_label("Help Contents").click();
    h.run();
    assert!(h.state().help_open);
    h.get_by_label("Saving for the Machine").click();
    h.run();
    assert_eq!(h.state().help_page, 5);
    assert!(h.query_by_label_contains("Start Again From a Cut writes a file").is_some(), "the page's text shows");

    assert!(!h.state().shown.shadows && !h.state().shown.light_follows_viewer, "both off at the start");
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
    assert!(h.state().shown.shadows && h.state().shown.light_follows_viewer);
}

/// Page Up puts the 2D and 3D views side by side, Page Down one above the other, the view in
/// use first; the same key again goes back to one view, and a click in the other view uses it.
#[test]
fn page_keys_show_both_views_at_once() {
    use crate::ui::app::Tiling;
    let mut h = job_with_square([5.0, 5.0]);
    h.run();
    let whole = h.state().view_rect;
    h.key_press(egui::Key::PageUp);
    h.run();
    h.run();
    assert_eq!(h.state().tiled, Some(Tiling::SideBySide));
    let left = h.state().view_rect;
    assert!(left.width() < whole.width() * 0.6, "{left:?} {whole:?}");
    assert!((left.height() - whole.height()).abs() < 1.0);
    // The square is still drawn where the 2D view says it is, inside the left half.
    let at = h.state().to_screen([5.0, 5.0]);
    assert!(left.contains(at), "{at:?} {left:?}");
    // A click in the right half makes the 3D view the one in use.
    click_at(&mut h, egui::pos2(whole.right() - 40.0, whole.center().y));
    assert!(h.state().view3d);
    h.key_press(egui::Key::PageDown);
    h.run();
    assert_eq!(h.state().tiled, Some(Tiling::Stacked));
    let top = h.state().view_rect;
    assert!(top.height() < whole.height() * 0.6 && top.top() < whole.center().y, "the 3D view in use goes on top: {top:?}");
    h.key_press(egui::Key::PageDown);
    h.run();
    assert_eq!(h.state().tiled, None);
}

/// The view toolbar's last two buttons are Tile Windows Vertical and Horizontal.
#[test]
fn toolbar_tiles_the_views() {
    use crate::ui::app::Tiling;
    let mut h = job_with_square([5.0, 5.0]);
    h.run();
    click(&mut h, "Tile Windows Vertical");
    assert_eq!(h.state().tiled, Some(Tiling::SideBySide));
    click(&mut h, "Tile Windows Horizontal");
    assert_eq!(h.state().tiled, Some(Tiling::Stacked));
    click(&mut h, "Tile Windows Horizontal");
    assert_eq!(h.state().tiled, None);
}

/// Space opens the last drawing form again.
#[test]
fn space_opens_the_last_drawing_form_again() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().selected.clear();
    h.run();
    h.key_press(egui::Key::Space);
    h.run();
    assert!(matches!(h.state().left, LeftForm::None), "nothing drawn yet: nothing to open");
    h.state_mut().start_draw(crate::ui::app::DrawKind::Star);
    h.run();
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(matches!(h.state().left, LeftForm::None));
    h.key_press(egui::Key::Space);
    h.run();
    assert!(matches!(&h.state().left, LeftForm::Draw(f) if f.kind == crate::ui::app::DrawKind::Star));
}

/// In a narrow window the two-sided buttons stay inside the view's toolbar.
#[test]
fn two_sided_buttons_fit_a_narrow_window() {
    let mut h = Harness::builder()
        .with_size(vec2(943.0, 700.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, app: &mut App| app.frame(ui), App::default());
    crate::ui::setup_style(&h.ctx);
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().right_open = true;
    h.state_mut().doc.job.two_sided = true;
    h.run();
    h.run();
    for name in ["Change flip direction", "Toggle Top / Bottom Side"] {
        let r = h.get_by_label(name).rect();
        assert!(r.right() <= 943.0 - 282.0, "{name} ends at {}", r.right());
    }
    click(&mut h, "Toggle Top / Bottom Side");
    assert_eq!(h.state().doc.active_face, 1);
}

/// `=` turns the Multi-Sided View on and off, only in a two-sided job, and Preview All Sides
/// leaves it on.
#[test]
fn equals_toggles_the_multi_sided_view() {
    let mut h = job_with_square([5.0, 5.0]);
    h.key_press(egui::Key::Equals);
    h.run();
    assert!(!h.state().carve.multi_sided, "a one-sided job has no other side");
    h.state_mut().doc.job.two_sided = true;
    h.key_press(egui::Key::Equals);
    h.run();
    assert!(h.state().carve.multi_sided);
    h.key_press(egui::Key::Equals);
    h.run();
    assert!(!h.state().carve.multi_sided);
    let mut op = crate::cam::toolpath::blank_op(
        crate::cam::toolpath::OpKind::Profile,
        "p".into(),
        crate::cam::toolpath::default_tools()[0].clone(),
        0.5,
        Vec::new(),
    );
    op.tool.dia = 0.5;
    h.state_mut().doc.toolpaths.push(crate::ui::app::Toolpath {
        group: None,
        op,
        visible: true,
        color: [0, 0, 0],
        moves: Default::default(),
        kept_moves: None,
        kept_steps: None,
        face: 1,
        sheet: 0,
    });
    h.state_mut().preview_all_sides();
    assert!(h.state().carve.multi_sided);
}

/// Two workspaces, as Affinity's personas: Design shows the drawing panel alone, Machining the
/// toolpath panel alone. The buttons switch, and opening something of the other side goes there.
#[test]
fn design_and_machining_workspaces_switch() {
    let mut h = harness();
    h.state_mut().persona = crate::ui::app::Persona::Design;
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let shown = |h: &Harness<'static, App>, label: &str| h.query_by_label(label).is_some();
    assert!(shown(&h, "Draw circle") || shown(&h, "Shapes"), "the drawing panel");
    assert!(!shown(&h, "Pocket toolpath"), "no toolpath panel in Design");
    click(&mut h, "Machining");
    assert_eq!(h.state().persona, crate::ui::app::Persona::Machining);
    assert!(shown(&h, "Pocket toolpath"), "the toolpath panel");
    assert!(!shown(&h, "Shapes"), "no drawing panel in Machining");
    // A toolpath form stays in Machining; back to Design with its button.
    click(&mut h, "Pocket toolpath");
    assert!(matches!(h.state().right, RightMode::Op { .. }));
    assert_eq!(h.state().persona, crate::ui::app::Persona::Machining);
    click(&mut h, "Design");
    assert_eq!(h.state().persona, crate::ui::app::Persona::Design, "the button wins over the open form");
    h.run();
    assert_eq!(h.state().persona, crate::ui::app::Persona::Design, "and stays");
    // Opening the preview goes to Machining by itself.
    h.state_mut().right = RightMode::Preview;
    h.run();
    assert_eq!(h.state().persona, crate::ui::app::Persona::Machining);
    // Opening the job's setup goes back to Design.
    h.state_mut().open_job_setup();
    h.run();
    assert_eq!(h.state().persona, crate::ui::app::Persona::Design);
}

#[test]
fn the_command_search_finds_and_does_a_command() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::K);
    h.run();
    assert!(h.state().palette.open, "Ctrl+K opens it");
    h.state_mut().palette.query = "circle".into();
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    h.run();
    assert!(!h.state().palette.open, "closed once done");
    assert!(matches!(h.state().left, LeftForm::Draw(_)), "the circle form is open: {:?}", std::mem::discriminant(&h.state().left));
}

/// A right click on a shape picks it and opens a menu of what it can do, each with its key:
/// copying then pasting from that menu makes a second shape, as Ctrl+C and Ctrl+V do.
#[test]
fn a_right_click_opens_a_menu_of_what_the_shape_can_do() {
    let mut h = job_with_square([5.0, 5.0]);
    let other = h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([12.0, 5.0], 2.0, 2.0, 0.0))], Prim::Free);
    h.run();
    // On the other square: it becomes the one chosen.
    let at = h.state().to_screen([13.0, 5.0]);
    right_click_at(&mut h, at);
    assert_eq!(h.state().selected, [other], "the shape under the pointer is picked");
    // The toolbar has a Copy button too: the menu's is drawn last, on top.
    h.get_all_by_label("Copy").last().unwrap().click();
    h.run();
    h.run();
    assert_eq!(h.state().clipboard.len(), 1, "copied from the menu");
    right_click_at(&mut h, at);
    h.get_all_by_label("Paste").last().unwrap().click();
    h.run();
    h.run();
    assert_eq!(h.state().doc.vectors.len(), 3, "pasted from the menu");
}

/// The person's requests: the rules in one menu with the sketch tools, and the rotation centre on
/// the selected shape's card, kept when asked and put back in the middle with a button.
#[test]
fn rules_menu_and_the_rotation_centre_on_the_card() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().left_tab = crate::ui::app::LeftTab::Drawing;
    h.run();
    // The rules, in one menu.
    click(&mut h, "Rules");
    click(&mut h, crate::ui::drawing::constraints::Kind::Parallel.name());
    assert!(matches!(&h.state().left, LeftForm::Xform(f) if f.kind == crate::ui::app::Xform::Constraints));
    h.key_press(egui::Key::Escape);
    h.run();
    // The card shows the rotation centre, in the middle to begin with.
    let id = h.state().doc.vectors[0].id;
    h.state_mut().selected = vec![id];
    h.run();
    h.get_by_label("Rotation centre");
    let middle = h.state().rotation_centre().unwrap();
    // Moved: the card says so.
    h.state_mut().set_rotation_centre(Some([middle[0] + 1.0, middle[1]]));
    h.state_mut().keep_rotate_centre = true;
    h.run();
    h.get_by_label("Rotation centre (moved)");
    // Another shape has its own centre, in its own middle; back on the first, its centre is still there.
    let other = h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([2.0, 2.0], 1.0, 1.0, 0.0))], Prim::Free);
    h.state_mut().selected = vec![other];
    h.run();
    let c = h.state().rotation_centre().unwrap();
    assert!((c[0] - 2.0).abs() < 1e-9 && (c[1] - 2.0).abs() < 1e-9, "{c:?}");
    // The person's bug: a centre set on one shape, then reset on another, is kept on the first.
    h.state_mut().set_rotation_centre(Some([2.5, 2.5]));
    click(&mut h, "To the middle");
    h.state_mut().selected = vec![id];
    assert_eq!(h.state().rotation_centre(), Some([middle[0] + 1.0, middle[1]]), "the first keeps its own");
    // Moving the shape takes its centre along.
    h.state_mut().translate_selected(3.0, 0.0);
    assert_eq!(h.state().rotation_centre(), Some([middle[0] + 4.0, middle[1]]));
    // Put back in the middle with the button.
    h.run();
    click(&mut h, "To the middle");
    let (lo, hi) = box_of(&h, id);
    assert_eq!(h.state().rotation_centre(), Some([(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0]));
}

/// The person's request: in the material window, Tab goes to the next box with all of it chosen,
/// so typing replaces it.
#[test]
fn tab_goes_to_the_next_box_with_its_number_chosen() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().open_job_setup();
    h.run();
    let boxes: Vec<egui::Rect> = h.get_all_by_role(egui::accesskit::Role::TextInput).map(|n| n.rect()).collect();
    assert!(boxes.len() >= 2);
    click_at(&mut h, boxes[0].center());
    let before = (h.state().doc.job.width, h.state().doc.job.height, h.state().doc.job.thickness);
    h.key_press(egui::Key::Tab);
    h.run();
    h.event(egui::Event::Text("77".into()));
    h.run();
    let after = (h.state().doc.job.width, h.state().doc.job.height, h.state().doc.job.thickness);
    // One of the next boxes now holds exactly 77: what was there was replaced, not added to.
    assert!(after != before, "{before:?} {after:?}");
    assert!([after.0, after.1, after.2].contains(&77.0), "{after:?}");
}

#[test]
fn a_layer_is_dragged_by_its_dots_in_the_list() {
    let (mut h, _) = job_with_shape(Prim::Rect { c: [5.0, 4.0], w: 6.0, h: 4.0, corner: 0.0 });
    for name in ["Second", "Third"] {
        h.state_mut().doc.layers.push(crate::ui::app::Layer::named(name));
    }
    h.state_mut().left = LeftForm::None;
    h.state_mut().left_tab = crate::ui::app::LeftTab::Layers;
    h.run();
    let grip = |h: &Harness<'static, App>, n: usize| h.get_by_label(&format!("Move layer {n}")).rect().center();
    let (from, to) = (grip(&h, 1), grip(&h, 3));
    drag(&mut h, from, to + vec2(0.0, 6.0));
    let names: Vec<&str> = h.state().doc.layers.iter().skip(1).map(|l| l.name.as_str()).collect();
    assert_eq!(names[0], "Third");
    assert_eq!(h.state().doc.vectors[0].layer, 2, "its shapes go with it");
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
