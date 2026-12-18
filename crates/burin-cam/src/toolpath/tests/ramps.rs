//! Tests of the ramps down into a profile: straight, zig-zag, spiral, along a lead.

use super::*;
use burin_geometry::geom::circle;

fn first_cut(moves: &[Move]) -> Vec<[f64; 3]> {
    cuts(moves)
}

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    (0..3).all(|k| (a[k] - b[k]).abs() < 1e-9)
}

#[test]
fn ramp_descends_gradually() {
    let mut o = op(OpKind::Profile, vec![Path::closed(circle([5.0, 5.0], 2.0))]);
    o.ramp = true;
    o.ramp_distance = 2.0;
    let cut = cuts(&generate(&o, M, &SHEET, None).unwrap());
    let between = cut.iter().filter(|p| p[2] < -0.01 && p[2] > -0.12).count();
    assert!(between > 3, "the first pass goes down along the way ({between})");
}

#[test]
fn a_ramp_can_be_set_by_angle_and_a_spiral_goes_all_the_way_round() {
    let mut o = ring_op();
    o.cut_depth = 0.5;
    o.ramp = true;
    o.ramp_by_angle = true;
    o.ramp_angle = 45.0;
    // At 45 degrees, half an inch down takes half an inch along.
    let c = first_cut(&generate(&o, M, &SHEET, None).unwrap());
    let at = |x: f64, c: &[[f64; 3]]| c.iter().find(|p| (p[0] - x).abs() < 1e-9 && p[2] > -0.5 + 1e-9).is_some();
    assert!(c.iter().any(|p| (p[2] + 0.5).abs() < 1e-9));
    assert!(!at(9.9, &c));
    let down: Vec<_> = c.iter().filter(|p| p[2] > -0.499).collect();
    assert!(down.iter().all(|p| p[2] <= 0.0));
    // Spiral: only at the end of the whole way round does it reach full depth.
    o.ramp_by_angle = false;
    o.ramp_kind = RampKind::Spiral;
    let c = first_cut(&generate(&o, M, &SHEET, None).unwrap());
    let first_full = c.iter().position(|p| (p[2] + 0.5).abs() < 1e-9).unwrap();
    // The corners passed on the way down are all still shallower.
    let corners_on_the_way =
        c[..first_full].iter().filter(|p| ((p[0] - 5.0).abs() - 2.0).abs() < 1e-9 && ((p[1] - 5.0).abs() - 2.0).abs() < 1e-9).count();
    assert!(corners_on_the_way >= 4, "{corners_on_the_way} in {:?}", &c[..first_full]);
}

#[test]
fn a_zig_zag_goes_down_forward_and_back_before_cutting() {
    let mut o = ring_op();
    o.cut_depth = 0.5;
    o.ramp = true;
    o.ramp_distance = 1.0;
    o.ramp_kind = RampKind::ZigZag;
    o.start_at = StartAt::Keep;
    let c = first_cut(&generate(&o, M, &SHEET, None).unwrap());
    // Start at the first point at the top; 1 along at half depth; back at full depth.
    let start = c[0];
    let turn = c.iter().position(|p| (p[2] + 0.25).abs() < 1e-9).expect("half way down");
    assert!(((c[turn][0] - start[0]).hypot(c[turn][1] - start[1]) - 1.0).abs() < 1e-9, "{:?}", c[turn]);
    let back = c[turn + 1];
    assert!((back[0] - start[0]).abs() < 1e-9 && (back[1] - start[1]).abs() < 1e-9 && (back[2] + 0.5).abs() < 1e-9, "{back:?}");
}

#[test]
fn a_ramp_can_run_down_the_lead() {
    let mut o = lead_op(Side::Outside);
    o.ramp = true;
    o.ramp_on_lead = true;
    o.lead_circular = true;
    o.lead_radius = 0.5;
    o.lead_distance = 0.75;
    let c = cuts(&generate(&o, M, &SHEET, None).unwrap());
    assert!(c[0][2].abs() < 1e-9, "starts at the surface: {:?}", c[0]);
    let start = c.iter().position(|p| (p[1] - 7.125).abs() < 1e-3 && (p[0] - 5.0).abs() < 1e-3).unwrap();
    assert!((c[start][2] + 0.25).abs() < 1e-9, "at depth when it reaches the cut");
    assert!(c[1..start].windows(2).all(|w| w[1][2] <= w[0][2]), "going down all the way");
}

#[test]
fn a_zig_zag_on_the_lead_goes_most_of_the_way_along_it_and_back() {
    let mut o = lead_op(Side::Outside);
    o.ramp = true;
    o.ramp_on_lead = true;
    o.ramp_kind = RampKind::ZigZag;
    o.lead_circular = false;
    o.lead_distance = 0.8;
    let c = cuts(&generate(&o, M, &SHEET, None).unwrap());
    let first = c[0];
    assert!(first[2].abs() < 1e-9, "starts at the surface: {first:?}");
    let turn = c[1];
    let gone = (turn[0] - first[0]).hypot(turn[1] - first[1]);
    assert!((gone - 0.8 * 0.95).abs() < 1e-6, "95% of the lead: {gone}");
    assert!((turn[2] + 0.125).abs() < 1e-9, "half way down there: {turn:?}");
    assert!(
        (c[2][0] - first[0]).abs() < 1e-9 && (c[2][1] - first[1]).abs() < 1e-9 && (c[2][2] + 0.25).abs() < 1e-9,
        "back at the start, at depth: {:?}",
        c[2]
    );
}

/// Ramps in passes: the tool never leaves the loop's line between passes; a straight ramp's next pass ramps on
/// from where the last ended; a zig-zag goes along the loop and back; a spiral comes down with
/// no lap between depths and one at the bottom.
#[test]
fn ramps_stay_on_the_loop_and_follow_on_from_pass_to_pass() {
    let on_square = |p: &[f64; 3]| {
        let (dx, dy) = ((p[0] - 5.0).abs(), (p[1] - 5.0).abs());
        (dx.max(dy) - 2.0).abs() < 1e-6
    };
    let length = |c: &[[f64; 3]]| c.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum::<f64>();
    for kind in [RampKind::Smooth, RampKind::ZigZag, RampKind::Spiral] {
        let mut o = ring_op();
        o.start_at = StartAt::Keep;
        o.tool.pass_depth = 1.0;
        o.cut_depth = 3.0;
        o.ramp = true;
        o.ramp_kind = kind;
        o.ramp_distance = 5.0;
        o.overcut = 0.0;
        let c = cuts(&generate(&o, M, &SHEET, None).unwrap());
        // Every point on the square, and every move along one of its sides.
        assert!(c.iter().all(on_square), "{kind:?} left the loop");
        assert!(c.windows(2).all(|w| (w[0][0] - w[1][0]).abs() < 1e-9 || (w[0][1] - w[1][1]).abs() < 1e-9), "{kind:?} cut across");
        let expected = match kind {
            // Each pass a ramp of 5 then a lap of 16.
            RampKind::Smooth => 3.0 * (5.0 + 16.0),
            // Each pass 5 there and 5 back, then a lap.
            RampKind::ZigZag => 3.0 * (10.0 + 16.0),
            // Three laps down, one at the bottom.
            RampKind::Spiral => 4.0 * 16.0,
        };
        assert!((length(&c) - expected).abs() < 1e-6, "{kind:?}: {} against {expected}", length(&c));
    }
}

#[test]
fn a_ramp_by_angle_stops_at_its_longest() {
    let mut o = ring_op();
    o.cut_depth = 0.5;
    o.ramp = true;
    o.ramp_by_angle = true;
    o.ramp_angle = 5.0;
    // At 5 degrees, half an inch down takes over five inches. A straight ramp isn't limited.
    let whole = 0.5 / 5f64.to_radians().tan();
    o.ramp_angle_limit = 2.0;
    assert!((ramp_distance(&o, 0.0, -0.5) - whole).abs() < 1e-9);
    // A zig-zag stays within the limit by going there and back more times.
    o.ramp_kind = RampKind::ZigZag;
    let each = 2.0 * 2.0 * 5f64.to_radians().tan();
    let times = (0.5 / each) as usize;
    let times = if 0.5 - times as f64 * each > each * 0.1 { times + 1 } else { times };
    assert_eq!(zig_zag(&o, 0.5), (2.0, times));
    assert!(times > 1);
    // A steeper one, within the limit, drops half the depth on each leg.
    o.ramp_angle = 45.0;
    let (leg, times) = zig_zag(&o, 0.5);
    assert!((leg - 0.25).abs() < 1e-9 && times == 1, "{leg} {times}");
    // An angle that makes no sense counts as 45 degrees.
    o.ramp_angle = 120.0;
    assert_eq!(zig_zag(&o, 0.5), (leg, 1));
}

/// A zig-zag down a round lead: from the lead's far end straight to the point 95% of the way
/// along its arc, half way down, back to the far end at depth, then round the arc to the cut.
#[test]
fn a_zig_zag_goes_down_a_round_lead_and_then_follows_its_arc() {
    let mut o = lead_op(Side::Outside);
    (o.ramp, o.ramp_on_lead, o.ramp_kind) = (true, true, RampKind::ZigZag);
    (o.lead_circular, o.lead_radius, o.lead_distance) = (true, 0.5, 0.75);
    let c = cuts(&safe(&o));
    // The cut starts at the middle of the top side; the arc's centre is its radius further out.
    let reach = c.iter().position(|p| (p[0] - 5.0).abs() < 1e-9 && (p[1] - 7.125).abs() < 1e-9).expect("the start of the cut");
    let from_centre = |p: &[f64; 3]| (p[0] - 5.0).hypot(p[1] - 7.625);
    assert!(reach >= 5, "a lead of several points: {reach}");
    assert!(c[0][2].abs() < 1e-9, "starts at the surface: {:?}", c[0]);
    assert!((c[1][2] + 0.125).abs() < 1e-9, "half way down at the turn: {:?}", c[1]);
    assert!((from_centre(&c[1]) - 0.5).abs() < 2e-3, "the turn is on the arc: {}", from_centre(&c[1]));
    // The arc is 0.75 long and the turn 95% of the way along it: 0.0375 short of the cut.
    let short = (c[1][0] - 5.0).hypot(c[1][1] - 7.125);
    assert!((short - 0.0375).abs() < 1e-3, "{short}");
    assert!(
        (c[2][0] - c[0][0]).abs() < 1e-9 && (c[2][1] - c[0][1]).abs() < 1e-9 && (c[2][2] + 0.25).abs() < 1e-9,
        "back at depth: {:?}",
        c[2]
    );
    for p in &c[2..=reach] {
        assert!((from_centre(p) - 0.5).abs() < 1e-6 && (p[2] + 0.25).abs() < 1e-9, "round the arc at depth: {p:?}");
    }
    assert!(c[2..=reach].windows(2).all(|w| w[1][0] > w[0][0]), "towards the cut all the way");
}

/// A ramp the whole way round has no way round on an open line: it goes down along the whole
/// line and back, half the depth each way, then cuts the line at depth.
#[test]
fn a_whole_way_ramp_on_an_open_line_goes_down_there_and_back() {
    let mut o = op(OpKind::Profile, vec![Path::open(vec![[2.0, 5.0], [8.0, 5.0]])]);
    (o.side, o.cut_depth, o.tool.pass_depth) = (Side::On, 0.25, 10.0);
    (o.ramp, o.ramp_kind) = (true, RampKind::Spiral);
    let passes = runs(&safe(&o));
    assert_eq!(passes.len(), 1);
    let mut c = passes[0].clone();
    c.dedup();
    let expected = [[2.0, 5.0, 0.0], [8.0, 5.0, -0.125], [2.0, 5.0, -0.25], [8.0, 5.0, -0.25]];
    assert!(c.len() == 4 && c.iter().zip(expected).all(|(a, b)| near(*a, b)), "{c:?}");
}
