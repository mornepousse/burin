//! Tests of the curves of a DXF drawing: splines, and polylines whose sides bow out.

use crate::geometry::geom::{Path, NEAR, SAME};

/// The lines of a drawing in millimetres.
fn drawn(text: &str) -> Vec<Path> {
    super::read(text.as_bytes(), true).unwrap().shapes.into_iter().map(|s| s.path).collect()
}

/// A DXF file with these entities, each given as its lines of code and value.
fn dxf(entities: &str) -> String {
    format!("0\nSECTION\n2\nENTITIES\n{entities}0\nENDSEC\n0\nEOF\n")
}

#[test]
fn a_spline_is_followed_by_its_control_points() {
    // A clamped cubic from (0,0) to (3,0): one Bezier curve, whose middle is at (1.5, 1.5).
    let text = dxf("0\nSPLINE\n70\n8\n71\n3\n72\n8\n73\n4\n40\n0\n40\n0\n40\n0\n40\n0\n40\n1\n40\n1\n40\n1\n40\n1\n10\n0\n20\n0\n10\n0\n20\n2\n10\n3\n20\n2\n10\n3\n20\n0\n");
    let paths = drawn(&text);
    assert_eq!(paths.len(), 1);
    let p = &paths[0];
    assert!(!p.closed);
    assert_eq!(p.pts[0], [0.0, 0.0]);
    assert!((p.pts[p.pts.len() - 1][0] - 3.0).abs() < SAME);
    let top = p.pts.iter().map(|q| q[1]).fold(f64::MIN, f64::max);
    assert!((top - 1.5).abs() < 0.01, "{top}");
}

#[test]
fn a_rational_spline_draws_a_true_circle() {
    // The classic circle from nine weighted points on a square.
    let s = std::f64::consts::FRAC_1_SQRT_2;
    let pts = [
        (1.0, 0.0, 1.0),
        (1.0, 1.0, s),
        (0.0, 1.0, 1.0),
        (-1.0, 1.0, s),
        (-1.0, 0.0, 1.0),
        (-1.0, -1.0, s),
        (0.0, -1.0, 1.0),
        (1.0, -1.0, s),
        (1.0, 0.0, 1.0),
    ];
    let mut e = String::from("0\nSPLINE\n70\n13\n71\n2\n72\n12\n73\n9\n");
    for k in [0.0, 0.0, 0.0, 0.25, 0.25, 0.5, 0.5, 0.75, 0.75, 1.0, 1.0, 1.0] {
        e += &format!("40\n{k}\n");
    }
    for (x, y, w) in pts {
        e += &format!("41\n{w}\n10\n{x}\n20\n{y}\n");
    }
    let paths = drawn(&dxf(&e));
    assert!(paths[0].closed);
    for q in &paths[0].pts {
        assert!((q[0].hypot(q[1]) - 1.0).abs() < NEAR, "{q:?}");
    }
}

#[test]
fn a_spline_with_only_points_to_pass_through_still_comes_in() {
    let text = dxf("0\nSPLINE\n71\n3\n74\n3\n11\n0\n21\n0\n11\n1\n21\n1\n11\n2\n21\n0\n");
    let p = &drawn(&text)[0];
    assert!(p.pts.len() > 3);
    assert!(p.pts.iter().any(|q| (q[0] - 1.0).abs() < 0.02 && (q[1] - 1.0).abs() < 0.02));
}

#[test]
fn a_bowed_polyline_side_becomes_a_curve_the_right_way_round() {
    // Bulge 1 is a half circle; positive turns counter-clockwise, so it passes under the chord.
    let text = dxf("0\nLWPOLYLINE\n90\n2\n70\n0\n10\n0\n20\n0\n42\n1\n10\n2\n20\n0\n");
    let p = &drawn(&text)[0];
    assert!(p.pts.len() > 8);
    assert_eq!(p.pts[0], [0.0, 0.0]);
    assert_eq!(p.pts[p.pts.len() - 1], [2.0, 0.0]);
    let low = p.pts.iter().map(|q| q[1]).fold(f64::MAX, f64::min);
    assert!((low + 1.0).abs() < 0.01, "{low}");
    for q in &p.pts {
        assert!(((q[0] - 1.0).hypot(q[1]) - 1.0).abs() < NEAR, "{q:?}");
    }
    // Negative goes the other way, and a closed outline bows on its closing side too.
    let up = dxf("0\nLWPOLYLINE\n70\n1\n10\n0\n20\n0\n10\n2\n20\n0\n42\n-1\n");
    let p = &drawn(&up)[0];
    assert!(p.closed);
    let high = p.pts.iter().map(|q| q[1]).fold(f64::MIN, f64::max);
    assert!(high.abs() < SAME, "the side from the second point back to the first bows down: {high}");
}

#[test]
fn straight_polylines_are_left_alone() {
    let text = dxf("0\nLWPOLYLINE\n70\n1\n10\n0\n20\n0\n10\n2\n20\n0\n10\n2\n20\n2\n");
    assert_eq!(drawn(&text)[0].pts.len(), 3);
}
