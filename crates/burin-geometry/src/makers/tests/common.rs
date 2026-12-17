//! The board, the cutter and the play are brought within their ranges wherever they come from.

use crate::makers::{catalogue, Common, Values};

#[test]
fn a_cutter_of_nothing_or_less_is_the_narrowest() {
    assert_eq!(Common::new(18.0, 0.0, 0.1).cutter(), 0.5);
    assert_eq!(Common::new(18.0, -6.0, 0.1).cutter(), 0.5);
    assert_eq!(Common::new(18.0, 80.0, 0.1).cutter(), 50.0);
    assert!(Common::new(18.0, 0.0, 0.1).relief() > 0.0, "the corners are still cleared");
}

#[test]
fn a_negative_play_is_none_and_a_big_one_two_millimetres() {
    assert_eq!(Common::new(18.0, 6.0, -0.3).play(), 0.0);
    assert_eq!(Common::new(18.0, 6.0, 5.0).play(), 2.0);
}

#[test]
fn a_huge_board_is_the_thickest_and_one_of_nothing_the_thinnest() {
    assert_eq!(Common::new(1000.0, 6.0, 0.1).thickness(), 100.0);
    assert_eq!(Common::new(0.0, 6.0, 0.1).thickness(), 1.0);
    assert_eq!(Common::new(f64::NAN, f64::NAN, f64::NAN), Common::new(1.0, 0.5, 0.0));
}

#[test]
fn a_cutter_of_nothing_makes_what_the_narrowest_cutter_makes() {
    for maker in catalogue() {
        let values = Values::starting(maker.settings);
        let zero = maker.pieces(&values, &Common::new(18.0, 0.0, 0.1));
        assert_eq!(zero, maker.pieces(&values, &Common::new(18.0, 0.5, 0.1)), "{}", maker.key);
    }
}
