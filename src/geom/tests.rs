//! Tests of the geometry.

use super::*;

#[test]
fn the_length_of_a_line_adds_its_pieces_from_the_first_to_the_last() {
    assert_eq!(polyline_length(&[]), 0.0);
    assert_eq!(polyline_length(&[[3.0, 4.0]]), 0.0);
    assert_eq!(polyline_length(&[[3.0, 4.0], [3.0, 4.0], [3.0, 4.0]]), 0.0, "pieces of no length add nothing");
    // An open line: the way back from the last point to the first isn't counted.
    assert_eq!(polyline_length(&[[0.0, 0.0], [3.0, 0.0], [3.0, 4.0]]), 7.0);
    assert_eq!(polyline_length(&[[0.0, 0.0], [3.0, 4.0]]), 5.0, "a slanted piece is measured straight");
    // The order shows where rounding eats the small pieces: after the long one each 1 is lost,
    // before it they add up to a 2 that stays.
    let long_first = [[0.0, 0.0], [1e16, 0.0], [1e16, 1.0], [1e16, 2.0]];
    let long_last: Vec<P> = long_first.iter().rev().copied().collect();
    assert_eq!(polyline_length(&long_first), 1e16);
    assert_eq!(polyline_length(&long_last), 1e16 + 2.0);
    // Point by point it is the same sum, to the last bit, as adding the pieces of the list.
    let wavy: Vec<P> = (0..200).map(|k| [k as f64 * 0.37, (k as f64 * 0.9).sin() * 3.1]).collect();
    for pts in [&[][..], &[[3.0, 4.0]][..], &long_first[..], &long_last[..], &wavy[..]] {
        let pieces: f64 = pts.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum();
        assert_eq!(polyline_length(pts).to_bits(), pieces.to_bits());
        assert_eq!(length_through(pts.iter().map(|p| (*p, 0.5)).map(|p| p.0)).to_bits(), pieces.to_bits());
    }
}

#[test]
fn the_distance_field_is_what_measuring_against_every_segment_gives() {
    // A wavy outline with a hole, so blocks see many segments at about the same distance.
    let outer: Vec<P> = (0..300)
        .map(|k| {
            let a = k as f64 / 300.0 * std::f64::consts::TAU;
            let r = 5.0 + 0.7 * (7.0 * a).sin();
            [6.0 + r * a.cos(), 6.0 + r * a.sin()]
        })
        .collect();
    let paths = vec![Path::closed(outer), Path::closed(circle([6.5, 5.5], 1.3))];
    let f = Field::build(&paths, 0.4, 200).unwrap();
    let segs: Vec<(P, P)> = paths.iter().flat_map(|p| p.segments()).collect();
    for iy in 0..f.ny {
        for ix in 0..f.nx {
            let p = [f.x0 + ix as f64 * f.cell, f.y0 + iy as f64 * f.cell];
            let best = segs.iter().map(|(a, b)| dist2_seg(p, *a, *b)).fold(f64::MAX, f64::min).sqrt() as f32;
            assert_eq!(f.at(ix, iy).abs(), best, "at {ix},{iy}");
        }
    }
}

/// A wide, gentle arc (a plate's side, radius 700, 3° of it) is drawn with steps that stay
/// within `ARC_SAG_MM` of it; a small one keeps steps of 1/128 of a turn. The same arc in an inch
/// job, its sizes in inches, is drawn with the same steps: as close to it on the part.
#[test]
fn an_arc_is_drawn_close_to_its_curve_however_wide() {
    let (r, turn) = (700.0f64, 3f64.to_radians());
    let (a, b) = ([r, 0.0], [r * turn.cos(), r * turn.sin()]);
    let pts: Vec<P> = std::iter::once(a).chain(bow_points(a, b, (turn / 4.0).tan(), arc_sag(true))).chain(std::iter::once(b)).collect();
    for w in pts.windows(2) {
        let mid = [(w[0][0] + w[1][0]) / 2.0, (w[0][1] + w[1][1]) / 2.0];
        let off = r - mid[0].hypot(mid[1]);
        assert!(off <= ARC_SAG_MM + SAME, "a step strays {off:.4} from the arc");
    }
    let inch = |p: P| [p[0] / 25.4, p[1] / 25.4];
    let in_inches = bow_points(inch(a), inch(b), (turn / 4.0).tan(), arc_sag(false));
    assert_eq!(in_inches.len() + 2, pts.len(), "as many steps in inches as in millimetres");
    let all: Vec<P> = std::iter::once(inch(a)).chain(in_inches).chain(std::iter::once(inch(b))).collect();
    for w in all.windows(2) {
        let mid = [(w[0][0] + w[1][0]) / 2.0, (w[0][1] + w[1][1]) / 2.0];
        let off = (r / 25.4 - mid[0].hypot(mid[1])) * 25.4;
        assert!(off <= ARC_SAG_MM + SAME, "a step strays {off:.4} mm from the arc in an inch job");
    }
    // Taken as it stands in inches, the tolerance would let steps stray 25 times further.
    assert!(bow_points(inch(a), inch(b), (turn / 4.0).tan(), ARC_SAG_MM).len() + 2 < pts.len() / 2);
    let small = bow_points([1.0, 0.0], [-1.0, 0.0], 1.0, arc_sag(true));
    assert_eq!(small.len(), 63, "half a turn of a small circle: 64 steps");
}

#[test]
fn offset_of_a_circle_has_the_right_radius() {
    let c = [Path::closed(circle([5.0, 5.0], 1.2))];
    let f = Field::build(&c, 0.5, 300).unwrap();
    let out = f.contours(-0.125);
    assert_eq!(out.len(), 1);
    for p in &out[0] {
        let r = ((p[0] - 5.0).powi(2) + (p[1] - 5.0).powi(2)).sqrt();
        assert!((r - 1.325).abs() < 0.01, "radius {r}");
    }
}

#[test]
fn inside_contour_has_the_right_size() {
    let c = [Path::closed(rect([0.0, 0.0], 4.0, 4.0, 0.0))];
    let f = Field::build(&c, 0.2, 200).unwrap();
    let loops = f.contours(0.5);
    assert_eq!(loops.len(), 1);
    assert!((signed_area(&loops[0]).abs() - 9.0).abs() < 0.05);
}

#[test]
fn holes_are_respected() {
    let shape = vec![Path::closed(rect([0.0, 0.0], 6.0, 6.0, 0.0)), Path::closed(rect([0.0, 0.0], 2.0, 2.0, 0.0))];
    assert!(!inside_even_odd(&shape, [0.0, 0.0]));
    assert!(inside_even_odd(&shape, [2.0, 0.0]));
    let f = Field::build(&shape, 0.2, 200).unwrap();
    assert!(f.sample(0.0, 0.0) < 0.0);
    assert!(f.sample(2.0, 0.0) > 0.0);
}

#[test]
fn weld_and_subtract_give_the_right_area() {
    let a = [Path::closed(rect([0.0, 0.0], 2.0, 2.0, 0.0))];
    let b = [Path::closed(rect([1.0, 0.0], 2.0, 2.0, 0.0))];
    let area = |p: Vec<Path>| p.iter().map(|q| signed_area(&q.pts).abs()).sum::<f64>();
    assert!((area(boolean(&a, &b, BoolOp::Weld)) - 6.0).abs() < 1e-3);
    assert!((area(boolean(&a, &b, BoolOp::Subtract)) - 2.0).abs() < 1e-3);
    assert!((area(boolean(&a, &b, BoolOp::Intersect)) - 2.0).abs() < 1e-3);
}

#[test]
fn text_makes_letter_outlines_with_the_asked_height() {
    let t = text_paths("H", 1.0, [0.0, 0.0]);
    assert_eq!(t.len(), 1);
    let (lo, hi) = bbox(&t).unwrap();
    assert!((hi[1] - lo[1] - 1.0).abs() < 0.01, "height {}", hi[1] - lo[1]);
    assert!(lo[1].abs() < 0.01, "sits on the baseline, bottom {}", lo[1]);
    // The letter O has an outer outline and a hole.
    assert_eq!(text_paths("O", 1.0, [0.0, 0.0]).len(), 2);
}

#[test]
fn dxf_round_trip_keeps_shapes() {
    let shapes = vec![Path::closed(rect([1.0, 1.0], 2.0, 2.0, 0.0)), Path::open(vec![[0.0, 0.0], [3.0, 4.0]])];
    assert_eq!(dxf_read(&dxf_write(&shapes)).len(), 2);
    let read = dxf_read(&dxf_write(&shapes));
    assert!(read[0].closed && !read[1].closed);
    assert_eq!(read[1].pts[1], [3.0, 4.0]);
    let circle = "0\nSECTION\n2\nENTITIES\n0\nCIRCLE\n10\n1\n20\n2\n40\n3\n0\nLINE\n10\n0\n20\n0\n11\n1\n21\n1\n0\nENDSEC\n0\nEOF\n";
    let read = dxf_read(circle);
    assert_eq!(read.len(), 2);
    assert!(read[0].closed);
}

/// A DXF file with these entities, each given as its lines of code and value.
fn dxf(entities: &str) -> String {
    format!("0\nSECTION\n2\nENTITIES\n{entities}0\nENDSEC\n0\nEOF\n")
}

#[test]
fn a_spline_is_followed_by_its_control_points() {
    // A clamped cubic from (0,0) to (3,0): one Bezier curve, whose middle is at (1.5, 1.5).
    let text = dxf("0\nSPLINE\n70\n8\n71\n3\n72\n8\n73\n4\n40\n0\n40\n0\n40\n0\n40\n0\n40\n1\n40\n1\n40\n1\n40\n1\n10\n0\n20\n0\n10\n0\n20\n2\n10\n3\n20\n2\n10\n3\n20\n0\n");
    let paths = dxf_read(&text);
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
    let paths = dxf_read(&dxf(&e));
    assert!(paths[0].closed);
    for q in &paths[0].pts {
        assert!((q[0].hypot(q[1]) - 1.0).abs() < NEAR, "{q:?}");
    }
}

#[test]
fn a_spline_with_only_points_to_pass_through_still_comes_in() {
    let text = dxf("0\nSPLINE\n71\n3\n74\n3\n11\n0\n21\n0\n11\n1\n21\n1\n11\n2\n21\n0\n");
    let p = &dxf_read(&text)[0];
    assert!(p.pts.len() > 3);
    assert!(p.pts.iter().any(|q| (q[0] - 1.0).abs() < 0.02 && (q[1] - 1.0).abs() < 0.02));
}

#[test]
fn a_bowed_polyline_side_becomes_a_curve_the_right_way_round() {
    // Bulge 1 is a half circle; positive turns counter-clockwise, so it passes under the chord.
    let text = dxf("0\nLWPOLYLINE\n90\n2\n70\n0\n10\n0\n20\n0\n42\n1\n10\n2\n20\n0\n");
    let p = &dxf_read(&text)[0];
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
    let p = &dxf_read(&up)[0];
    assert!(p.closed);
    let high = p.pts.iter().map(|q| q[1]).fold(f64::MIN, f64::max);
    assert!(high.abs() < SAME, "the side from the second point back to the first bows down: {high}");
}

#[test]
fn straight_polylines_are_left_alone() {
    let text = dxf("0\nLWPOLYLINE\n70\n1\n10\n0\n20\n0\n10\n2\n20\n0\n10\n2\n20\n2\n");
    assert_eq!(dxf_read(&text)[0].pts.len(), 3);
}

/// A tab is drawn along the shape it stands on: its direction is the nearest side's.
#[test]
fn a_tab_lies_along_its_shape() {
    let square = Path::closed(vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]]);
    let (_, d) = tab_direction(&square, [10.0, 4.0]).unwrap();
    assert!(d[0].abs() < SAME && (d[1] - 1.0).abs() < SAME, "{d:?}");
    let (_, d) = tab_direction(&square, [5.0, 0.1]).unwrap();
    assert!((d[0] - 1.0).abs() < SAME, "{d:?}");
}
