//! The interface in French and in English.

use super::*;

#[test]
fn the_language_changes_at_once_from_the_preferences() {
    let _english_again = InFrench::start();
    crate::set_language(crate::i18n::Lang::english());
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().help.prefs.open = true;
    h.run();
    h.get_by_label("Language");
    click(&mut h, "Français");
    h.run();
    assert_eq!(crate::i18n::language(), crate::i18n::Lang::from_code("fr").unwrap());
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
        .work
        .doc
        .add_vector(vec![crate::geom::Path::closed(crate::geom::rect([5.0, 5.0], 2.0, 2.0, 0.0))], crate::project::Prim::Free);
    h.state_mut().work.selection.shapes = vec![id];
    h.run();
    h.get_by_label("Modifier les formes");
    h.get_by_label("Créer une pièce");
    assert_eq!(h.state().work.doc.layers[0].name, "Calque 1");
    // A message with something filled in.
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::ArrowRight);
    h.run();
    assert!(h.state().work.notices.status.starts_with("Sélection déplacée de"), "{}", h.state().work.notices.status);
    assert!(!h.state().work.notices.status.contains("Moved"));
    // The saved quality isn't translated, only what's shown of it.
    assert_eq!(h.state().model3d.view.surface.quality.name(), crate::ui::app::Quality3d::Balanced.name());
}

#[test]
fn files_for_the_machine_are_the_same_in_either_language() {
    let mut a = App::for_tests();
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
