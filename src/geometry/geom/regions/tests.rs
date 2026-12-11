//! Tests of growing and shrinking a region.

use super::*;
use crate::geometry::geom::{signed_area, P};

#[test]
fn a_region_grows_and_shrinks_exactly() {
    let square = vec![[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]];
    let hole = vec![[1.0, 1.0], [3.0, 1.0], [3.0, 3.0], [1.0, 3.0]];
    let area = |loops: &[Vec<P>]| loops.iter().map(|l| signed_area(l)).sum::<f64>();
    let sharp = grown(std::slice::from_ref(&square), 0.5, true, 0.005);
    assert_eq!(sharp[0].len(), 4, "a square still: {sharp:?}");
    assert!((area(&sharp) - 25.0).abs() < crate::geometry::geom::NEAR);
    let round = grown(std::slice::from_ref(&square), 0.5, false, 0.005);
    let exact = 16.0 + 4.0 * 2.0 + std::f64::consts::PI * 0.25;
    assert!((area(&round) - exact).abs() < 0.02 && round[0].len() > 12, "{} for {exact}", area(&round));
    assert!(
        (area(&grown(std::slice::from_ref(&square), -0.5, false, 0.005)) - 9.0).abs() < crate::geometry::geom::NEAR,
        "inside, corners stay sharp"
    );
    // With a hole: it closes in as the outline goes out.
    let ring = grown(&[square.clone(), hole], 0.5, true, 0.005);
    assert!((area(&ring) - (25.0 - 1.0)).abs() < crate::geometry::geom::NEAR, "{ring:?}");
    assert!(grown(&[square], -2.5, false, 0.005).is_empty(), "nothing left");
}
