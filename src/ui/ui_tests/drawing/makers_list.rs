//! The Make tab's list of models: it folds to the model chosen, so the model's settings and its button come right
//! under it, and lets go of a model of another family.

use super::makers::make_tab_open;
use super::*;

/// The height of the tests' window, in points.
const WINDOW_HEIGHT: f32 = 1040.0;

/// The Make tab on Home and Workshop with its last model, the spool, chosen.
fn spool_chosen() -> Harness<'static, App> {
    let mut h = make_tab_open();
    click(&mut h, "Home and Workshop");
    click(&mut h, "Spool");
    h
}

#[test]
fn a_chosen_model_folds_the_list_and_its_button_is_on_the_first_screen() {
    let h = spool_chosen();
    assert!(h.query_by_label("Bird House").is_none(), "the other models are folded away");
    assert!(h.query_by_label("Spool").is_some() && h.query_by_label("Show all models").is_some());
    let button = h.get_by_label("Place on the Sheet").rect();
    assert!(button.top() >= 0.0 && button.bottom() <= WINDOW_HEIGHT, "the button is at {button:?}, off the screen");
}

#[test]
fn show_all_models_brings_the_list_back_and_another_can_be_chosen() {
    let mut h = spool_chosen();
    click(&mut h, "Show all models");
    assert!(h.query_by_label("Bird House").is_some() && h.query_by_label("Desk Sign").is_some());
    assert_eq!(h.state().shape_windows.makers.chosen().map(|m| m.key), Some("spool"), "still chosen");
    click(&mut h, "Desk Sign");
    assert_eq!(h.state().shape_windows.makers.chosen().map(|m| m.key), Some("desk_sign"));
    assert!(h.query_by_label("Spool").is_none(), "folded to the desk sign");
}

#[test]
fn opening_another_family_lets_go_of_the_model_chosen() {
    let mut h = spool_chosen();
    click(&mut h, "Storage");
    assert!(h.state().shape_windows.makers.chosen().is_none());
    assert!(h.query_by_label("Place on the Sheet").is_none(), "no settings of the spool under the storage list");
    assert!(h.query_by_label("Compartment Tray").is_some() && h.query_by_label("Divider Tray").is_some());
    // Back to the spool's family: the whole list, nothing chosen.
    click(&mut h, "Home and Workshop");
    assert!(h.query_by_label("Bird House").is_some() && h.query_by_label("Place on the Sheet").is_none());
}
