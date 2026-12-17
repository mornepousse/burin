//! The stackable crate in the Make tab: its feet and hand holes come from the Assembly, which it starts stacked with
//! a hand hole in each end, and which takes them off.

use super::makers::make_tab_open;
use super::*;

/// The Make tab on the crate, chosen for the first time.
fn crate_chosen() -> Harness<'static, App> {
    let mut h = make_tab_open();
    click(&mut h, "Boxes");
    click(&mut h, "Stackable Crate");
    h
}

/// How tall the crate's long walls are drawn, feet included, in mm.
fn long_wall_height(h: &Harness<'static, App>) -> Option<f64> {
    h.state().shape_windows.makers.preview_pieces().into_iter().find(|(n, _)| *n == "Long Wall").map(|(_, size)| size[1])
}

#[test]
fn the_crate_starts_stacked_with_a_hand_hole_in_each_end() {
    let h = crate_chosen();
    let ticked = h.get_by_label("Stackable").accesskit_node().toggled();
    assert_eq!(ticked, Some(egui::accesskit::Toggled::True));
    assert_eq!(h.state().shape_windows.makers.preview_holes(), 2, "a hand hole in each end");
    assert!(long_wall_height(&h).is_some_and(|height| height > 150.0), "feet under the walls: {:?}", long_wall_height(&h));
    assert!(h.query_by_label("Hand holes in the ends").is_none(), "no option of its own repeats the Assembly");
}

#[test]
fn no_handle_takes_the_hand_holes_off_and_unticking_stackable_the_feet() {
    let mut h = crate_chosen();
    click(&mut h, "No handle");
    assert_eq!(h.state().shape_windows.makers.preview_holes(), 0);
    click(&mut h, "Stackable");
    assert_eq!(long_wall_height(&h), Some(150.0));
}
