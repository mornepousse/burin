//! Tests of profiles: where the tool runs beside a shape, its corners, its direction, open lines.

use super::*;
use burin_geometry::geom::{circle, rect};

fn circle_at(c: P, r: f64) -> Path {
    Path::closed(circle(c, r))
}

#[test]
fn outside_profile_runs_at_tool_radius_and_reaches_full_depth() {
    let o = op(OpKind::Profile, vec![Path::closed(circle([5.0, 5.0], 1.2))]);
    let moves = generate(&o, M, &SHEET, None).unwrap();
    let cut = cuts(&moves);
    let lowest = cut.iter().map(|p| p[2]).fold(0.0, f64::min);
    assert!((lowest + 0.5).abs() < 1e-9, "reaches the depth, got {lowest}");
    for p in cut.iter().filter(|p| p[2] < 0.0) {
        let r = ((p[0] - 5.0).powi(2) + (p[1] - 5.0).powi(2)).sqrt();
        assert!((r - 1.325).abs() < 0.015, "radius {r}");
    }
    assert_eq!(pass_count(0.0, 0.5, 0.125), 4);
    assert_eq!(pass_count(0.0, 1.0, 0.125), 8);
}

#[test]
fn inside_profile_stays_inside_and_directions_follow_climb() {
    let mut o = op(OpKind::Profile, vec![Path::closed(rect([5.0, 5.0], 4.0, 4.0, 0.0))]);
    o.side = Side::Inside;
    let cut = cuts(&generate(&o, M, &SHEET, None).unwrap());
    for p in cut.iter().filter(|p| p[2] < 0.0) {
        assert!(p[0] > 3.1 && p[0] < 6.9 && p[1] > 3.1 && p[1] < 6.9, "{p:?}");
    }
    // Climb inside runs counter-clockwise; outside runs clockwise.
    let area_of = |o: &Op| {
        let c: Vec<P> =
            cuts(&generate(o, M, &SHEET, None).unwrap()).iter().filter(|p| (p[2] + 0.125).abs() < 1e-9).map(|p| [p[0], p[1]]).collect();
        signed_area(&c)
    };
    assert!(area_of(&o) > 0.0);
    o.side = Side::Outside;
    assert!(area_of(&o) < 0.0);
    o.climb = false;
    assert!(area_of(&o) > 0.0);
}

#[test]
fn sharp_corners_reach_the_true_corner_of_the_offset() {
    let mut o = op(OpKind::Profile, vec![Path::closed(rect([5.0, 5.0], 4.0, 4.0, 0.0))]);
    o.tool.pass_depth = 10.0;
    o.cut_depth = 0.25;
    o.side = Side::Outside;
    let far = |o: &Op| cuts(&generate(o, M, &SHEET, None).unwrap()).iter().map(|p| (p[0] - 5.0).hypot(p[1] - 5.0)).fold(0.0, f64::max);
    let round = far(&o);
    o.sharp_corners = true;
    let sharp = far(&o);
    let corner = 2.125f64.hypot(2.125);
    assert!((sharp - corner).abs() < 1e-6, "{sharp} vs {corner}");
    assert!(round < corner - 0.02, "the tool's roundness otherwise: {round}");
    // Shapes inside each other keep the safe rounded way.
    o.paths.push(Path::closed(rect([5.0, 5.0], 1.0, 1.0, 0.0)));
    assert!(far(&o) < corner - 0.02);
}

#[test]
fn an_open_line_can_be_cut_there_and_back_without_lifting() {
    let line = vec![Path::open(vec![[2.0, 2.0], [8.0, 2.0]])];
    let mut o = op(OpKind::Profile, line);
    o.side = Side::On;
    o.tool.pass_depth = 0.25;
    o.cut_depth = 0.75;
    let start = |m: &[Move]| m.iter().filter(|m| !m.rapid && m.p[2] < -1e-9).map(|m| m.p).collect::<Vec<_>>();
    let one_way = generate(&o, M, &SHEET, None).unwrap();
    let (first, last) = (start(&one_way)[0], *start(&one_way).last().unwrap());
    assert!((first[0] - last[0]).abs() > 5.0, "each pass goes the same way: {first:?} {last:?}");
    assert!(one_way.iter().filter(|m| m.rapid).count() > 4, "and lifts to go back");

    o.zigzag_open = true;
    let both = generate(&o, M, &SHEET, None).unwrap();
    let cuts = start(&both);
    let at_depth = |z: f64| cuts.iter().filter(|p| (p[2] - z).abs() < 1e-9).map(|p| p[0]).collect::<Vec<_>>();
    assert_eq!(*at_depth(-0.25).last().unwrap(), 8.0);
    assert_eq!(*at_depth(-0.5).last().unwrap(), 2.0, "the second pass comes back");
    assert_eq!(*at_depth(-0.75).last().unwrap(), 8.0);
    // Nothing fast between the first cut and the last.
    let a = both.iter().position(|m| !m.rapid && m.p[2] < -1e-9).unwrap();
    let b = both.iter().rposition(|m| !m.rapid && m.p[2] < -1e-9).unwrap();
    assert!(both[a..=b].iter().all(|m| !m.rapid), "{:?}", &both[a..=b]);
}

#[test]
fn a_closed_shape_is_not_cut_there_and_back() {
    let mut o = op(OpKind::Profile, vec![Path::closed(rect([5.0, 5.0], 4.0, 4.0, 0.0))]);
    o.side = Side::Outside;
    o.tool.pass_depth = 0.25;
    o.cut_depth = 0.75;
    let plain = generate(&o, M, &SHEET, None).unwrap();
    o.zigzag_open = true;
    assert_eq!(generate(&o, M, &SHEET, None).unwrap(), plain);
}

#[test]
fn square_corners_give_way_where_they_would_cut_into_the_part() {
    // A notch 0.1 wide, in a shape cut with a 0.25 tool.
    let notched = vec![[3.0, 3.0], [7.0, 3.0], [7.0, 7.0], [5.05, 7.0], [5.05, 5.0], [4.95, 5.0], [4.95, 7.0], [3.0, 7.0]];
    let mut o = op(OpKind::Profile, vec![Path::closed(notched)]);
    o.tool.pass_depth = 10.0;
    o.cut_depth = 0.25;
    o.side = Side::Outside;
    o.sharp_corners = true;
    let c = cuts(&generate(&o, M, &SHEET, None).unwrap());
    for p in &c {
        assert!(distance_to_path([p[0], p[1]], &o.paths[0]) > 0.125 - 0.01, "into the part at {p:?}");
    }
    // A neighbour too close is the same.
    let mut o = op(OpKind::Profile, squares(&[[3.0, 3.0], [3.7, 3.0]]));
    o.tool.pass_depth = 10.0;
    o.cut_depth = 0.25;
    o.side = Side::Outside;
    o.sharp_corners = true;
    let c = cuts(&generate(&o, M, &SHEET, None).unwrap());
    for p in &c {
        for s in &o.paths {
            assert!(distance_to_path([p[0], p[1]], s) > 0.125 - 0.01, "into a neighbour at {p:?}");
        }
    }
}

#[test]
fn small_holes_on_a_big_sheet_are_all_cut() {
    // A 4 wide hole with a 3.125 tool leaves it very little room, 1100 away from the others.
    let holes: Vec<Path> = [[40.0, 140.0], [190.0, 140.0], [40.0, 670.0], [120.0, 700.0], [40.0, 1185.0], [73.0, 1185.0]]
        .iter()
        .map(|c| circle_at(*c, 2.0))
        .collect();
    let mut o = op(OpKind::Profile, holes.clone());
    o.tool.dia = 3.125;
    o.tool.pass_depth = 100.0;
    o.cut_depth = 3.0;
    o.side = Side::Inside;
    let c = cuts(&generate(&o, M, &SHEET, None).unwrap());
    for h in &holes {
        let b = bbox([h]).unwrap();
        let (x, y) = ((b.0[0] + b.1[0]) / 2.0, (b.0[1] + b.1[1]) / 2.0);
        let near: Vec<_> = c.iter().filter(|p| (p[0] - x).hypot(p[1] - y) < 3.0).collect();
        assert!(!near.is_empty(), "the hole at {x},{y} was lost");
        for p in near {
            assert!(((p[0] - x).hypot(p[1] - y) - (2.0 - 3.125 / 2.0)).abs() < 0.03, "{p:?}");
        }
    }
}

#[test]
fn inside_means_the_material_between_a_shape_and_a_far_hole_within_it() {
    // A plate with a hole far from its edge. Inside the plate means outside the hole.
    let (plate, hole) = (Path::closed(rect([500.0, 500.0], 900.0, 900.0, 0.0)), circle_at([500.0, 500.0], 5.0));
    let mut o = op(OpKind::Profile, vec![plate, hole]);
    o.tool.dia = 2.0;
    o.tool.pass_depth = 100.0;
    o.cut_depth = 1.0;
    o.side = Side::Inside;
    let c = cuts(&generate(&o, M, &SHEET, None).unwrap());
    let around: Vec<_> = c.iter().filter(|p| (p[0] - 500.0).hypot(p[1] - 500.0) < 50.0).collect();
    assert!(!around.is_empty());
    for p in around {
        assert!(((p[0] - 500.0).hypot(p[1] - 500.0) - 6.0).abs() < 0.03, "{p:?}");
    }
    assert!(c.iter().any(|p| (p[0] - 949.0).abs() < 0.02), "and inside the plate's edge");
    o.side = Side::Outside;
    let c = cuts(&generate(&o, M, &SHEET, None).unwrap());
    let around: Vec<_> = c.iter().filter(|p| (p[0] - 500.0).hypot(p[1] - 500.0) < 50.0).collect();
    for p in around {
        assert!(((p[0] - 500.0).hypot(p[1] - 500.0) - 4.0).abs() < 0.03, "{p:?}");
    }
}

#[test]
fn close_neighbours_still_share_their_outline() {
    let (a, b) = (Path::closed(rect([100.0, 100.0], 10.0, 10.0, 0.0)), Path::closed(rect([110.0, 100.0], 10.0, 10.0, 0.0)));
    let mut o = op(OpKind::Profile, vec![a, b]);
    o.tool.dia = 2.0;
    o.tool.pass_depth = 100.0;
    o.cut_depth = 1.0;
    o.side = Side::Outside;
    // Only one run around both, not one around each.
    let moves = generate(&o, M, &SHEET, None).unwrap();
    let plunges = moves.windows(2).filter(|w| w[0].rapid && !w[1].rapid).count();
    assert_eq!(plunges, 1);
}

#[test]
fn on_a_closed_line_turns_with_the_cut_direction() {
    for drawn_reversed in [false, true] {
        let mut pts = rect([5.0, 5.0], 4.0, 4.0, 0.0);
        if drawn_reversed {
            pts.reverse();
        }
        let mut o = op(OpKind::Profile, vec![Path::closed(pts)]);
        o.tool.pass_depth = 10.0;
        o.cut_depth = 0.1;
        o.side = Side::On;
        let turning = |o: &Op| {
            let c = cuts(&generate(o, M, &SHEET, None).unwrap());
            signed_area(&c.iter().map(|p| [p[0], p[1]]).collect::<Vec<_>>()) > 0.0
        };
        o.climb = true;
        assert!(!turning(&o), "climb goes clockwise as on the outside");
        o.climb = false;
        assert!(turning(&o));
    }
}

/// A closed shape with no size (three points a fraction of a thousandth of a millimetre apart)
/// has no direction to set off in, so no lead can be turned to it: like a shape whose points are
/// all the same one, it is cut where it is, to its depth, by a plunge on the spot. A lead a part
/// of its length, pointing wherever so small a shape happens to, would be worse than none.
#[test]
fn a_loop_with_no_size_is_cut_where_it_is() {
    let dots = [2e-10, 2e-9, 0.0].map(|s| vec![[5.0, 5.0], [5.0 + s, 5.0], [5.0, 5.0 + s]]);
    for (dot, out) in dots.into_iter().flat_map(|d| [(d.clone(), false), (d, true)]) {
        let said = format!("{dot:?}, lead out {out}");
        let mut o = op(OpKind::Profile, vec![Path::closed(dot)]);
        (o.side, o.cut_depth) = (Side::On, 0.25);
        (o.lead, o.lead_distance, o.lead_circular, o.lead_angle, o.lead_out) = (true, 0.5, false, 90.0, out);
        let cut = cuts(&safe(&o));
        let far = cut.iter().map(|p| (p[0] - 5.0).hypot(p[1] - 5.0)).fold(0.0, f64::max);
        assert!(far < 1e-8, "{said}: no lead, yet the tool cuts {far} away");
        assert!((cut.iter().map(|p| p[2]).fold(0.0, f64::min) + 0.25).abs() < 1e-9, "{said}: to its depth");
    }
}
