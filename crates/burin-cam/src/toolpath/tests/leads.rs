//! Tests of the leads into and out of a profile.

use super::*;
use burin_geometry::geom::{circle, rect};

/// A lead also stops short of the toolpath's other loops: coming in from
/// outside a square, it is cut where a neighbouring loop lies across its way.
#[test]
fn a_lead_stops_short_of_another_loop_of_the_toolpath() {
    let mut o = op(OpKind::Profile, vec![]);
    o.lead = true;
    o.lead_distance = 4.0;
    o.lead_circular = false;
    o.lead_angle = 90.0;
    let own = rect([0.0, 0.0], 4.0, 4.0, 0.0);
    let own = if signed_area(&own) > 0.0 { own } else { own.into_iter().rev().collect() };
    let side_sign = away_from_part(&own, true, Side::Outside);
    let alone = fitted_lead(&own, &[], Side::Outside, side_sign, &o);
    assert_eq!(alone, Some(4.0));
    // Where the lead goes: the far end of a lead at the loop's start.
    let start = own[0];
    let next = own[1];
    let len = (next[0] - start[0]).hypot(next[1] - start[1]);
    let t = [(next[0] - start[0]) / len, (next[1] - start[1]) / len];
    let far = lead_points_for(start, t, side_sign, &o, false, 4.0)[0];
    // A small loop around the point 2.5 mm out along the lead: the 6th point (2.22) is still
    // short of it, the 7th (2.67) inside, so 5 tenths are kept.
    let mid = [start[0] + (far[0] - start[0]) * 0.625, start[1] + (far[1] - start[1]) * 0.625];
    let neighbour = circle(mid, 0.2);
    assert_eq!(fitted_lead(&own, &[&neighbour], Side::Outside, side_sign, &o), Some(2.0));
}

/// The lead fitting: ten points at ninths of the lead, cut to
/// (k - 1) tenths at the first one across the loop. The saved jobs' four cases, and a 4 mm lead,
/// which comes in by tenths of 4 (0.4 mm), not by 0.25 mm steps, or not at all when its middle
/// point is already across.
#[test]
fn a_lead_into_a_small_loop_is_cut_to_tenths_where_it_crosses() {
    let lead_in = |loop_r: f64, lead: f64| {
        let mut o = op(OpKind::Profile, vec![]);
        o.lead = true;
        o.lead_distance = lead;
        o.lead_circular = false;
        o.lead_angle = 90.0;
        let pts = circle([0.0, 0.0], loop_r);
        let pts = if signed_area(&pts) > 0.0 { pts } else { pts.into_iter().rev().collect() };
        let side_sign = away_from_part(&pts, true, Side::Inside);
        fitted_lead(&pts, &[], Side::Inside, side_sign, &o)
    };
    let close = |a: Option<f64>, b: f64| a.is_some_and(|a| (a - b).abs() < 1e-9);
    assert!(close(lead_in(1.9125, 2.5), 2.5));
    assert!(close(lead_in(1.4625, 2.5), 2.5));
    assert!(close(lead_in(1.0125, 2.5), 1.75), "{:?}", lead_in(1.0125, 2.5));
    assert!(close(lead_in(0.9125, 2.5), 1.5), "{:?}", lead_in(0.9125, 2.5));
    // 2.6 across: the 7th point (4 x 6/9 = 2.67) is the first across, so 5 tenths of 4.
    assert!(close(lead_in(1.3, 4.0), 2.0), "{:?}", lead_in(1.3, 4.0));
    // 2.0 across: the middle point (4 x 5/9 = 2.22) is already across, so no lead at all.
    assert_eq!(lead_in(1.0, 4.0), None);
}

/// In a hole hardly wider than the tool, a lead is shortened until the tool stays inside
/// the hole, and left out when no length fits: the saved jobs' 5.2 mm hole with a 3.175 mm
/// tool takes 1.75 of a 2.5 lead, and a circular lead of radius 5 into a 5 mm hole none.
#[test]
fn a_lead_into_a_small_hole_is_shortened_or_left_out() {
    let hole = |r: f64| {
        let mut o = op(OpKind::Profile, vec![Path::closed(circle([20.0, 20.0], r))]);
        o.tool.dia = 3.175;
        o.tool.pass_depth = 10.0;
        o.cut_depth = 1.0;
        o.side = Side::Inside;
        o.lead = true;
        o.lead_distance = 2.5;
        o.lead_angle = 90.0;
        o.lead_circular = false;
        o
    };
    let far_from_centre = |o: &Op| {
        let moves = generate(o, M, &SHEET, None).unwrap();
        let c = cuts(&moves);
        (c[0][0] - 20.0).hypot(c[0][1] - 20.0)
    };
    // A wide hole keeps the whole lead: it starts 2.5 in from the loop.
    let wide = hole(6.0);
    assert!((far_from_centre(&wide) - (6.0 - 1.5875 - 2.5)).abs() < 0.05, "{}", far_from_centre(&wide));
    // In the 5.2 mm hole the loop has a radius of 1.0125, and the lead comes in 1.75 of it.
    let small = hole(2.6);
    assert!((far_from_centre(&small) - (1.75 - 1.0125)).abs() < 0.05, "{}", far_from_centre(&small));
    // A circular lead too big for a 5 mm hole is left out: the cut starts on the loop.
    let mut tiny = hole(2.5);
    tiny.allowance = -0.3;
    tiny.lead_circular = true;
    tiny.lead_radius = 5.0;
    tiny.lead_distance = 7.0;
    assert!((far_from_centre(&tiny) - (2.5 - 1.5875 + 0.3)).abs() < 0.05, "{}", far_from_centre(&tiny));
}

#[test]
fn a_lead_comes_in_from_the_waste_side() {
    // Starting at the middle of the top edge.
    let moves = generate(&lead_op(Side::Outside), M, &SHEET, None).unwrap();
    let c = cuts(&moves);
    let lead_start = c[0];
    assert!(lead_start[1] > 7.125 + 0.25, "from above the top, outside the part: {lead_start:?}");
    let moves = generate(&lead_op(Side::Inside), M, &SHEET, None).unwrap();
    let lead_start = cuts(&moves)[0];
    assert!(lead_start[1] < 6.875 - 0.25, "from below the top edge, inside it: {lead_start:?}");
}

#[test]
fn a_straight_lead_at_90_is_square_and_at_0_runs_along_the_cut() {
    let mut o = lead_op(Side::Outside);
    let c = cuts(&generate(&o, M, &SHEET, None).unwrap());
    let (a, b) = (c[0], c[1]);
    assert!((a[0] - b[0]).abs() < 1e-3, "straight down onto the edge: {a:?} {b:?}");
    assert!(((a[1] - b[1]).abs() - 0.5).abs() < 1e-3);
    o.lead_angle = 0.0;
    let c = cuts(&generate(&o, M, &SHEET, None).unwrap());
    assert!((c[0][1] - c[1][1]).abs() < 1e-3, "in line with the edge: {:?} {:?}", c[0], c[1]);
}

#[test]
fn a_circular_lead_is_tangent_to_the_cut() {
    let mut o = lead_op(Side::Outside);
    o.lead_circular = true;
    o.lead_radius = 0.5;
    o.lead_distance = 0.75;
    let c = cuts(&generate(&o, M, &SHEET, None).unwrap());
    // Several points on the arc, all the radius from one centre above the edge.
    let start_of_cut = c.iter().position(|p| (p[1] - 7.125).abs() < 1e-3 && (p[0] - 5.0).abs() < 1e-3).unwrap();
    assert!(start_of_cut >= 3, "{start_of_cut}");
    let centre = [5.0, 7.625];
    for p in &c[..start_of_cut] {
        assert!(((p[0] - centre[0]).hypot(p[1] - centre[1]) - 0.5).abs() < 1e-3, "{p:?}");
    }
}

#[test]
fn a_lead_out_and_an_overcut_carry_on_past_the_start() {
    let mut o = lead_op(Side::Outside);
    o.overcut = 0.3;
    o.lead_out = true;
    let c = cuts(&generate(&o, M, &SHEET, None).unwrap());
    let start = c[1];
    let last_visit = c.iter().rposition(|p| (p[0] - start[0]).abs() < 1e-3 && (p[1] - start[1]).abs() < 1e-3).unwrap();
    let after = &c[last_visit + 1..];
    assert!(after.len() >= 2, "{after:?}");
    let on_edge = after.iter().filter(|p| (p[1] - start[1]).abs() < 1e-3).map(|p| (p[0] - start[0]).abs()).fold(0.0, f64::max);
    assert!((on_edge - 0.3).abs() < 1e-3, "runs on by the overcut: {on_edge}");
    let (end, away) = (after[after.len() - 2], after[after.len() - 1]);
    assert!(away[1] > end[1] + 0.4, "and leaves on the waste side: {end:?} {away:?}");
}

/// A circular lead of a large radius is drawn within `ARC_SAG_MM` of its arc (the panels' 25 mm
/// leads strayed 0.07 mm with steps of 0.15 radians).
#[test]
fn a_wide_circular_lead_stays_on_its_arc() {
    let mut o = op(OpKind::Profile, vec![Path::closed(rect([100.0, 100.0], 80.0, 60.0, 0.0))]);
    o.side = Side::Outside;
    o.lead = true;
    o.lead_circular = true;
    o.lead_radius = 25.0;
    o.lead_distance = 25.0;
    let t = [1.0, 0.0];
    let pts = lead_points_for([0.0, 0.0], t, 1.0, &o, true, 25.0);
    let mut prev = [0.0, 0.0];
    for q in pts {
        // The arc's centre is 25 to the side of the start, away from the part.
        let mid = [(prev[0] + q[0]) / 2.0, (prev[1] + q[1]) / 2.0];
        let c = [0.0, -25.0];
        let off = 25.0 - (mid[0] - c[0]).hypot(mid[1] - c[1]);
        assert!(off.abs() <= burin_geometry::geom::ARC_SAG_MM + 1e-9, "a step strays {off:.4}");
        prev = q;
    }
}

/// A round lead in an inch job is drawn as closely as the same lead in millimetres: within
/// 0.005 mm of its arc, in as many steps. Taken as it stands in inches, the tolerance let a step
/// stray 0.127 mm.
#[test]
fn a_circular_lead_in_inches_is_as_close_to_its_arc_as_in_millimetres() {
    let lead = |tool: Tool, r: f64| {
        let mut o = blank_op(OpKind::Profile, "t".into(), tool, 0.5, vec![Path::closed(rect([10.0 * r, 10.0 * r], 8.0 * r, 6.0 * r, 0.0))]);
        (o.side, o.lead, o.lead_circular, o.lead_radius, o.lead_distance) = (Side::Outside, true, true, r, r);
        lead_points_for([0.0, 0.0], [1.0, 0.0], 1.0, &o, true, r)
    };
    let inch = tool("End Mill (0.25 inch)");
    let (in_inches, in_mm) = (lead(inch.clone(), 4.0), lead(inch.in_units(true), 4.0 * 25.4));
    assert_eq!(in_inches.len(), in_mm.len());
    let mut prev = [0.0, 0.0];
    for q in in_inches {
        let mid = [(prev[0] + q[0]) / 2.0, (prev[1] + q[1]) / 2.0];
        let off = (4.0 - mid[0].hypot(mid[1] + 4.0)) * 25.4;
        assert!((0.0..=burin_geometry::geom::ARC_SAG_MM + 1e-9).contains(&off), "a step strays {off:.5} mm");
        prev = q;
    }
}

#[test]
fn a_circular_lead_turns_at_most_a_quarter_of_the_way_round() {
    let mut o = lead_op(Side::Outside);
    o.lead_circular = true;
    o.lead_radius = 1.0;
    o.lead_distance = 100.0;
    let far = |points: Vec<P>| points.iter().map(|q| q[0].hypot(q[1])).fold(0.0, f64::max);
    // A quarter turn of radius 1 ends the square root of 2 away.
    assert!((far(lead_points([0.0, 0.0], [1.0, 0.0], 1.0, &o, false)) - 2f64.sqrt()).abs() < 1e-9);
    // A straight one at a meaningless angle comes in square.
    o.lead_circular = false;
    o.lead_distance = 2.0;
    o.lead_angle = 120.0;
    let start = lead_points([0.0, 0.0], [1.0, 0.0], 1.0, &o, false)[0];
    assert!(start[0].abs() < 1e-9 && (start[1].abs() - 2.0).abs() < 1e-9, "{start:?}");
}

/// A circular lead set by its turn: 60 degrees on a radius of 2 ends where a 60 degree arc
/// does (a chord of 2), whatever length was typed; past a quarter turn it stops at a quarter.
#[test]
fn a_circular_lead_can_be_set_by_how_far_it_turns() {
    let mut o = lead_op(Side::Outside);
    (o.lead_circular, o.lead_radius, o.lead_distance, o.lead_by_angle, o.lead_sweep) = (true, 2.0, 0.1, true, 60.0);
    assert!((o.lead_length() - 2.0 * 60f64.to_radians()).abs() < 1e-12);
    let far = |o: &Op| lead_points([0.0, 0.0], [1.0, 0.0], 1.0, o, false)[0];
    let start = far(&o);
    assert!((start[0].hypot(start[1]) - 2.0).abs() < 1e-9, "a chord as long as the radius: {start:?}");
    o.lead_sweep = 150.0;
    let start = far(&o);
    assert!((start[0].hypot(start[1]) - 2.0 * 2f64.sqrt()).abs() < 1e-9, "a quarter turn at most");
    // Set by length again, the typed length counts.
    o.lead_by_angle = false;
    assert_eq!(o.lead_length(), 0.1);
}

// ----- Profiles: leads on open lines, ramps on leads, loops with no size -----

/// An open line has no waste side to fit a lead to: the lead comes in square on the right of the
/// way it is cut, whole, and goes out the same side, at every pass.
#[test]
fn an_open_line_is_led_into_and_out_of_at_every_pass() {
    let mut o = op(OpKind::Profile, vec![Path::open(vec![[2.0, 5.0], [8.0, 5.0]])]);
    (o.side, o.cut_depth) = (Side::On, 0.25);
    (o.lead, o.lead_distance, o.lead_circular, o.lead_angle, o.lead_out) = (true, 0.5, false, 90.0, true);
    let passes = runs(&safe(&o));
    assert_eq!(passes.len(), pass_count(0.0, 0.25, o.tool.pass_depth), "one stretch of cutting for each pass");
    for (run, z) in passes.iter().zip([-0.125, -0.25]) {
        let mut flat: Vec<P> = run.iter().map(|p| [p[0], p[1]]).collect();
        flat.dedup();
        assert_eq!(flat, vec![[2.0, 4.5], [2.0, 5.0], [8.0, 5.0], [8.0, 4.5]], "in by the lead, along the line, out by the lead");
        assert!(run.iter().all(|p| (p[2] - z).abs() < 1e-9), "the whole pass at {z}: {run:?}");
    }
    // Cut there and back, a line with leads still starts every pass from its lead.
    o.zigzag_open = true;
    let back = runs(&safe(&o));
    assert!(back.len() == 2 && back.iter().all(|run| run[0][0] == 2.0 && run[0][1] == 4.5), "{back:?}");
}

/// A lead whose very first stretch crosses another loop of the toolpath is left out: the cut
/// then starts on its own loop.
#[test]
fn a_lead_with_another_loop_right_beside_it_is_left_out() {
    // Two squares 0.3 apart, cut outside with a 0.25 tool: their loops pass 0.05 from each other.
    let squares = vec![Path::closed(rect([3.0, 5.0], 2.0, 2.0, 0.0)), Path::closed(rect([5.3, 5.0], 2.0, 2.0, 0.0))];
    let mut o = op(OpKind::Profile, squares);
    (o.tool.pass_depth, o.cut_depth) = (10.0, 0.25);
    (o.lead, o.lead_distance, o.lead_circular, o.lead_angle) = (true, 0.5, false, 90.0);
    // Every loop starts at the middle of its right side: the first square's faces the second.
    o.start_at = StartAt::Near(3);
    let passes = runs(&safe(&o));
    assert_eq!(passes.len(), 2, "one stretch for each square");
    let left = passes.iter().find(|run| run.iter().all(|p| p[0] < 4.15)).expect("the first square's loop keeps to its own side");
    assert!((left[0][0] - 4.125).abs() < 1e-6 && (left[0][1] - 5.0).abs() < 1e-6, "it starts on its loop, with no lead: {:?}", left[0]);
    let right = passes.iter().find(|run| run.iter().any(|p| p[0] > 6.0)).unwrap();
    assert!((right[0][0] - 6.925).abs() < 1e-6, "the other square's lead has room and is whole: {:?}", right[0]);
    // The tool's edge never comes inside either square.
    for p in passes.iter().flatten() {
        let off = |cx: f64| ((p[0] - cx).abs() - 1.0).max(0.0).hypot(((p[1] - 5.0).abs() - 1.0).max(0.0));
        assert!(off(3.0) >= 0.125 - 1e-3 && off(5.3) >= 0.125 - 1e-3, "{p:?}");
    }
}
