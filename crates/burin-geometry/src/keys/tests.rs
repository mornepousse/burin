use super::*;
use crate::geom::{area_of, Path};

fn key() -> Butterfly {
    Butterfly { length: 60.0, width: 30.0, waist: 14.0, play: 0.1, cutter: 6.0 }
}

fn bounds(pts: &[crate::geom::P]) -> [f64; 4] {
    let xs = pts.iter().map(|p| p[0]);
    let ys = pts.iter().map(|p| p[1]);
    [xs.clone().fold(f64::MAX, f64::min), xs.fold(f64::MIN, f64::max), ys.clone().fold(f64::MAX, f64::min), ys.fold(f64::MIN, f64::max)]
}

#[test]
fn a_pocket_is_a_bow_tie_with_rounded_corners_and_the_key_fits_it() {
    let k = key();
    assert_eq!(k.check(), Ok(()));
    let pocket = k.pocket([100.0, 50.0], [1.0, 0.0]);
    let [x0, x1, y0, y1] = bounds(&pocket);
    // Its ends straight and 60 apart; its corners rounded, so a little under 30 wide.
    assert!((x1 - x0 - 60.0).abs() < 1e-9 && y1 - y0 < 30.0 && y1 - y0 > 27.0, "{:?}", [x0, x1, y0, y1]);
    assert!(((x0 + x1) / 2.0 - 100.0).abs() < 1e-9 && ((y0 + y1) / 2.0 - 50.0).abs() < 1e-9);
    // Rounded: more points than the six corners, and narrowest at the waist.
    assert!(pocket.len() > 6);
    let at_waist: Vec<f64> = pocket.iter().filter(|p| (p[0] - 100.0).abs() < 1.0).map(|p| p[1]).collect();
    // The waist, its corners rounded for the cutter, a little over 14 wide.
    assert!(at_waist.iter().all(|y| (y - 50.0).abs() < 7.5), "{at_waist:?}");
    // The key is smaller by the play all round, and its area a little less than the pocket's.
    let key = k.key([100.0, 50.0], [1.0, 0.0]);
    let [kx0, kx1, ..] = bounds(&key);
    assert!((kx1 - kx0 - 59.8).abs() < 1e-9);
    let (a, b) = (area_of(&Path::closed(pocket.clone())).abs(), area_of(&Path::closed(key)).abs());
    assert!(b < a && b > a * 0.95, "{a} {b}");
}

#[test]
fn a_key_turns_with_the_joint() {
    let k = key();
    let up = k.pocket([0.0, 0.0], [0.0, 1.0]);
    let [x0, x1, y0, y1] = bounds(&up);
    assert!((y1 - y0 - 60.0).abs() < 1e-9 && x1 - x0 < 30.0 && x1 - x0 > 27.0);
}

#[test]
fn keys_that_cant_be_made_say_why() {
    assert_eq!(Butterfly { waist: 30.0, ..key() }.check(), Err(KeyProblem::NoWaist));
    assert_eq!(Butterfly { waist: 5.0, ..key() }.check(), Err(KeyProblem::TooNarrowForTheCutter));
    assert_eq!(Butterfly { length: 0.0, ..key() }.check(), Err(KeyProblem::NotASize));
}
