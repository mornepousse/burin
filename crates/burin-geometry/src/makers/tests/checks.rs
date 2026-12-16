//! Pieces the cutter can't cut are refused.

use crate::geom::rect;
use crate::makers::{machinable, Common, MakerProblem, Piece};

/// A plate with a slot this wide in it.
fn slotted(width: f64) -> Piece {
    let plate: Vec<[f64; 2]> = vec![[0.0, 0.0], [60.0, 0.0], [60.0, 40.0], [0.0, 40.0]];
    Piece::new("Test", plate).with_cut(rect([30.0, 20.0], 30.0, width, 0.0))
}

#[test]
fn a_big_cutter_is_refused_where_it_does_not_fit() {
    let refused = machinable(&[slotted(4.0)], &Common::new(18.0, 12.0, 0.1));
    let Err(MakerProblem::NarrowerThanCutter { width, .. }) = refused else { panic!("{refused:?}") };
    assert!((width - 4.0).abs() < 0.5, "{width}");
}

#[test]
fn a_cutter_that_fits_is_let_through() {
    assert_eq!(machinable(&[slotted(4.0)], &Common::new(18.0, 3.0, 0.1)), Ok(()));
}

#[test]
fn a_pocket_too_narrow_is_refused_too() {
    let plate: Vec<[f64; 2]> = vec![[0.0, 0.0], [60.0, 0.0], [60.0, 40.0], [0.0, 40.0]];
    let piece = Piece::new("Test", plate).with_pocket(rect([30.0, 20.0], 30.0, 4.0, 0.0), 5.0);
    assert!(matches!(machinable(&[piece], &Common::new(18.0, 6.0, 0.1)), Err(MakerProblem::NarrowerThanCutter { .. })));
}

#[test]
fn a_drilled_hole_is_never_refused() {
    let plate: Vec<[f64; 2]> = vec![[0.0, 0.0], [60.0, 0.0], [60.0, 40.0], [0.0, 40.0]];
    let piece = Piece::new("Test", plate).with_drill([30.0, 20.0], 2.0);
    assert_eq!(machinable(&[piece], &Common::new(18.0, 12.0, 0.1)), Ok(()));
}
