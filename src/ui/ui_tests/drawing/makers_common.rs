//! The board, the cutter and the play at the top of the Make tab: brought within their ranges, in the job's unit.

use super::makers::make_tab_open;
use super::*;
use crate::project::Units;

/// The numbers the tab's boxes show.
fn numbers(h: &Harness<'_, App>) -> Vec<f64> {
    h.query_all_by_role(egui::accesskit::Role::TextInput).filter_map(|b| b.value()?.parse().ok()).collect()
}

#[test]
fn a_cutter_of_nothing_a_negative_play_and_a_huge_board_are_brought_within_their_ranges() {
    let mut h = make_tab_open();
    click(&mut h, "Mechanical Parts");
    click(&mut h, "Hole Pattern");
    let makers = &mut h.state_mut().shape_windows.makers;
    makers.set_thickness(1000.0);
    makers.set_cutter(0.0);
    makers.set_play(-0.5);
    h.run();
    let shown = numbers(&h);
    assert_eq!(shown[..3], [100.0, 0.5, 0.0], "{shown:?}");
    h.state_mut().shape_windows.makers.set_cutter(-6.0);
    h.run();
    assert_eq!(numbers(&h)[1], 0.5);
}

#[test]
fn in_an_inch_job_the_narrowest_cutter_shows_in_inches() {
    let mut h = make_tab_open();
    h.state_mut().work.doc.job.units = Units::Inches;
    h.run();
    h.state_mut().shape_windows.makers.set_cutter(0.0);
    h.run();
    let cutter = numbers(&h)[1];
    assert!((cutter - 0.5 / 25.4).abs() < 1e-4, "{cutter}");
}
