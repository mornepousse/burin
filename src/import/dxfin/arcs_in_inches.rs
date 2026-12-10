//! A test that arcs are followed as closely in an inch drawing as in a millimetre one.

use super::*;

/// A bowed side and an ellipse drawn in inches are followed as closely on the part as the
/// same ones in millimetres: the same number of steps, not a 25th of them.
#[test]
fn a_drawing_in_inches_is_followed_as_closely_as_one_in_millimetres() {
    let drawing = |k: f64| {
        let n = |v: f64| v * k;
        format!(
            "0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\n0\n90\n2\n70\n0\n10\n0\n20\n0\n42\n0.2\n10\n{}\n20\n0\n0\nELLIPSE\n8\n0\n10\n0\n20\n0\n11\n{}\n21\n0\n40\n0.5\n41\n0\n42\n6.283185307179586\n0\nENDSEC\n0\nEOF\n",
            n(500.0),
            n(300.0)
        )
    };
    let counts = |shapes: Vec<Shape>| shapes.iter().map(|s| s.path.pts.len()).collect::<Vec<_>>();
    let mm = counts(read(&drawing(1.0), crate::geom::arc_sag(true)));
    let inch = counts(read(&drawing(1.0 / 25.4), crate::geom::arc_sag(false)));
    assert_eq!(mm.len(), 2);
    assert_eq!(inch, mm);
    // With the millimetre number taken as inches the steps were far fewer.
    let coarse = counts(read(&drawing(1.0 / 25.4), crate::geom::ARC_SAG_MM));
    assert!(coarse[0] * 3 < mm[0] && coarse[1] * 2 < mm[1], "{coarse:?} {mm:?}");
    // The bowed side stays within 0.005 mm of its arc, in inches.
    let side = &read(&drawing(1.0 / 25.4), crate::geom::arc_sag(false))[0].path.pts;
    let (chord, bulge) = (500.0 / 25.4, 0.2f64);
    let radius = chord * (1.0 + bulge * bulge) / (4.0 * bulge);
    let centre = [chord / 2.0, radius - bulge * chord / 2.0];
    for w in side.windows(2) {
        let mid = [(w[0][0] + w[1][0]) / 2.0, (w[0][1] + w[1][1]) / 2.0];
        let off = (radius - (mid[0] - centre[0]).hypot(mid[1] - centre[1])) * 25.4;
        assert!((0.0..=crate::geom::ARC_SAG_MM + 1e-9).contains(&off), "a step strays {off:.5} mm");
    }
}
