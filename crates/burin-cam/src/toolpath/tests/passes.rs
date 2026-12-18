//! Tests of the depths a cut is made in, and of the separate last pass.

use super::*;
use burin_geometry::geom::rect;

#[test]
fn hand_set_passes_are_used_only_for_the_depth_they_were_set_for() {
    let mut o = ring_op();
    o.cut_depth = 0.5;
    o.passes = vec![0.1, 0.3, 0.5];
    let z: std::collections::BTreeSet<i64> =
        cuts(&generate(&o, M, &SHEET, None).unwrap()).iter().map(|p| (p[2] * 1000.0).round() as i64).collect();
    assert!(z.contains(&-100) && z.contains(&-300) && z.contains(&-500), "{z:?}");
    assert_eq!(pass_list(&o), [0.1, 0.3, 0.5]);
    // Changing the depth afterwards goes back to the tool's own passes.
    o.cut_depth = 0.4;
    assert_eq!(pass_list(&o), [0.4]);
}

#[test]
fn the_deepest_cut_is_known_for_each_kind() {
    let mut o = ring_op();
    o.cut_depth = 0.7;
    assert_eq!(deepest_cut(&o), 0.7);
    o.kind = OpKind::Finish3D;
    assert_eq!(deepest_cut(&o), 0.0, "a 3D finish depends on its model");
    o.kind = OpKind::VCarve;
    o.flat_depth = 0.2;
    o.start_depth = 0.1;
    assert!((deepest_cut(&o) - 0.3).abs() < 1e-9);
}

#[test]
fn passes_follow_the_tools_pass_depth() {
    // Near enough to one pass is one pass, up to 1% over.
    assert_eq!(passes_for(10.0, 10.0, false), [10.0]);
    assert_eq!(passes_for(10.05, 10.0, false), [10.05]);
    assert_eq!(passes_for(10.2, 10.0, false), [10.2], "too little left over to be worth a second pass");
    // Up to a tenth of a pass left over is shared out, not given a pass of its own.
    assert_eq!(passes_for(20.5, 10.0, false).len(), 2);
    assert_eq!(passes_for(21.5, 10.0, false).len(), 3);
    // Keeping exactly to the pass depth leaves the rest for a short last pass.
    assert_eq!(passes_for(21.5, 10.0, true), [10.0, 20.0, 21.5]);
    assert_eq!(passes_for(20.05, 10.0, true).len(), 2, "under 1% left over isn't worth a pass");
    assert_eq!(passes_for(5.0, 0.0, false), [5.0]);
}

#[test]
fn a_last_pass_thickness_is_left_for_the_end() {
    assert_eq!(passes_with_last(21.0, 10.0, 1.0), [10.0, 20.0, 21.0]);
    assert_eq!(passes_with_last(5.0, 10.0, 8.0), [5.0], "more than the whole depth");
    // As thick as the whole depth: no pass at the top that would cut nothing.
    assert_eq!(passes_with_last(1.0, 2.0, 1.0), [1.0], "the whole depth");
    assert_eq!(passes_with_last(21.5, 10.0, 0.0).len(), 3);
}

#[test]
fn the_real_depth_is_measured_from_the_cutting_moves() {
    let m = |z: f64, rapid: bool| Move { p: [0.0, 0.0, z], rapid, join: false };
    assert_eq!(deepest_move(&[m(5.0, true), m(-3.0, false), m(-1.0, false), m(-9.0, true)]), 3.0, "a rapid is no cut");
    assert_eq!(deepest_move(&[m(5.0, true)]), 0.0);
}

#[test]
fn a_new_depth_keeps_the_way_passes_were_set_up() {
    let mut o = op(OpKind::Profile, vec![Path::closed(rect([20.0, 20.0], 30.0, 30.0, 0.0))]);
    o.tool.pass_depth = 2.0;
    o.cut_depth = 5.0;
    // A list for another depth doesn't count, but what was asked for does.
    o.passes = vec![2.0, 3.0];
    o.last_thickness = 1.0;
    assert_eq!(pass_list(&o), [2.0, 4.0, 5.0]);
    o.last_thickness = 0.0;
    o.keep_exact = true;
    o.cut_depth = 5.0;
    assert_eq!(pass_list(&o), [2.0, 4.0, 5.0]);
    o.keep_exact = false;
    assert_eq!(pass_list(&o).len(), 3);
    // A saved list for this very depth is used as it stands.
    o.last_thickness = 1.0;
    o.passes = vec![1.5, 5.0];
    assert_eq!(pass_list(&o), [1.5, 5.0]);
}

#[test]
fn a_separate_last_pass_finishes_each_shape_before_the_next() {
    let squares = vec![Path::closed(rect([10.0, 10.0], 4.0, 4.0, 0.0)), Path::closed(rect([30.0, 10.0], 4.0, 4.0, 0.0))];
    let mut o = op(OpKind::Profile, squares);
    o.side = Side::Outside;
    o.tool.pass_depth = 0.25;
    o.cut_depth = 0.75;
    o.last_pass = true;
    o.last_allowance = 0.05;
    let moves = generate(&o, M, &SHEET, None).unwrap();
    let cuts: Vec<[f64; 3]> = moves.iter().filter(|m| !m.rapid && m.p[2] < -1e-9).map(|m| m.p).collect();
    let shape = |p: &[f64; 3]| if p[0] < 20.0 { 0 } else { 1 };
    // All of one shape, then all of the other.
    let turns = cuts.windows(2).filter(|w| shape(&w[0]) != shape(&w[1])).count();
    assert_eq!(turns, 1, "{cuts:?}");
    // The rough loop stops a depth short: the last depth is only cut on the finish loop.
    let r = o.tool.dia / 2.0;
    let mut links = 0;
    for p in &cuts {
        let c = if shape(p) == 0 { 10.0 } else { 30.0 };
        // Distance from the square itself, so the rounded corners count the same as the sides.
        let off = ((p[0] - c).abs() - 2.0).max(0.0).hypot(((p[1] - 10.0).abs() - 2.0).max(0.0));
        if (p[2] + 0.75).abs() < 1e-9 {
            assert!((off - r).abs() < 0.02, "bottom only at the finish: {p:?} {off}");
        } else if (off - r).abs() < 0.02 {
            // The one move across to the finish loop, still at the height above it.
            links += 1;
        } else {
            assert!((off - r - 0.05).abs() < 0.02, "above that with the allowance: {p:?} {off}");
        }
    }
    assert_eq!(links, 2);
}

#[test]
fn the_finish_follows_the_rough_loop_without_a_lift() {
    let mut o = op(OpKind::Profile, vec![Path::closed(rect([10.0, 10.0], 4.0, 4.0, 0.0))]);
    o.side = Side::Outside;
    o.tool.pass_depth = 0.25;
    o.cut_depth = 0.75;
    o.last_pass = true;
    o.last_allowance = 0.05;
    let moves = generate(&o, M, &SHEET, None).unwrap();
    let first = moves.iter().position(|m| !m.rapid && m.p[2] < -1e-9).unwrap();
    let bottom = moves.iter().position(|m| (m.p[2] + 0.75).abs() < 1e-9).unwrap();
    assert!(moves[first..bottom].iter().all(|m| !m.rapid && m.p[2] < -1e-9), "stays in the cut: {:?}", &moves[first..=bottom]);
    // Across at the height it was at, and only then down.
    assert!((moves[bottom - 1].p[2] + 0.5).abs() < 1e-9);
    assert_eq!(moves[bottom - 1].p[..2], moves[bottom].p[..2]);
    assert!(moves[bottom..].iter().skip_while(|m| !m.rapid).all(|m| m.rapid || m.p[2] > -1e-9));

    // A ramp or a lead brings its own way in, so the tool lifts first.
    o.ramp = true;
    o.ramp_distance = 0.5;
    let moves = generate(&o, M, &SHEET, None).unwrap();
    let bottom = moves.iter().position(|m| (m.p[2] + 0.75).abs() < 1e-9).unwrap();
    assert!(moves[..bottom].iter().rev().take_while(|m| m.p[2] < 1e-9).count() < bottom);
    assert!(moves[..bottom].iter().rev().any(|m| m.rapid));
}

#[test]
fn the_finish_starts_where_the_tool_is_and_can_run_the_other_way() {
    let mut o = op(OpKind::Profile, vec![Path::closed(rect([10.0, 10.0], 4.0, 4.0, 0.0))]);
    o.side = Side::Outside;
    o.tool.pass_depth = 0.25;
    o.cut_depth = 0.5;
    o.last_pass = true;
    o.last_allowance = 0.05;
    let area = |moves: &[Move], at_bottom: bool| {
        let pts: Vec<[f64; 3]> =
            moves.iter().filter(|m| !m.rapid && ((m.p[2] + 0.5).abs() < 1e-9) == at_bottom && m.p[2] < -1e-9).map(|m| m.p).collect();
        (0..pts.len()).map(|i| pts[i][0] * pts[(i + 1) % pts.len()][1] - pts[(i + 1) % pts.len()][0] * pts[i][1]).sum::<f64>()
    };
    let same = generate(&o, M, &SHEET, None).unwrap();
    assert!(area(&same, false) * area(&same, true) > 0.0, "same way round");
    // The way across is no longer than the allowance plus the gap to the nearest corner point.
    let bottom = same.iter().position(|m| (m.p[2] + 0.5).abs() < 1e-9).unwrap();
    let (a, b) = (same[bottom - 2].p, same[bottom - 1].p);
    assert!((a[0] - b[0]).hypot(a[1] - b[1]) < 0.2, "{a:?} {b:?}");
    o.last_reverse = true;
    let back = generate(&o, M, &SHEET, None).unwrap();
    assert!(area(&back, false) * area(&back, true) < 0.0, "the other way round");
}

#[test]
fn a_whole_way_ramp_takes_the_rough_loop_to_the_last_depth_too() {
    let mut o = op(OpKind::Profile, vec![Path::closed(rect([10.0, 10.0], 4.0, 4.0, 0.0))]);
    o.side = Side::Outside;
    o.tool.pass_depth = 0.25;
    o.cut_depth = 0.5;
    o.last_pass = true;
    o.last_allowance = 0.05;
    o.ramp = true;
    o.ramp_kind = RampKind::Spiral;
    let moves = generate(&o, M, &SHEET, None).unwrap();
    let r = o.tool.dia / 2.0;
    let gap = |p: &[f64; 3]| ((p[0] - 10.0).abs() - 2.0).max(0.0).hypot(((p[1] - 10.0).abs() - 2.0).max(0.0)) - r;
    let at_bottom: Vec<f64> = moves.iter().filter(|m| !m.rapid && (m.p[2] + 0.5).abs() < 1e-9).map(|m| gap(&m.p)).collect();
    assert!(at_bottom.iter().any(|g| (g - 0.05).abs() < 0.02), "rough at the last depth");
    assert!(at_bottom.iter().any(|g| g.abs() < 0.02), "finish at the last depth");
}

#[test]
fn no_allowance_means_no_separate_last_pass() {
    let mut o = op(OpKind::Profile, vec![Path::closed(rect([10.0, 10.0], 4.0, 4.0, 0.0))]);
    o.side = Side::Outside;
    o.tool.pass_depth = 0.25;
    o.cut_depth = 0.5;
    let plain = generate(&o, M, &SHEET, None).unwrap();
    o.last_pass = true;
    o.last_allowance = 0.0;
    assert_eq!(generate(&o, M, &SHEET, None).unwrap().len(), plain.len());
}

#[test]
fn with_one_pass_a_separate_last_pass_changes_nothing() {
    let mut o = op(OpKind::Profile, vec![Path::closed(rect([10.0, 10.0], 4.0, 4.0, 0.0))]);
    o.side = Side::Outside;
    o.tool.pass_depth = 10.0;
    o.cut_depth = 0.25;
    let plain = generate(&o, M, &SHEET, None).unwrap();
    o.last_pass = true;
    o.last_allowance = 0.05;
    assert_eq!(generate(&o, M, &SHEET, None).unwrap(), plain);
}

#[test]
fn a_single_pass_with_a_separate_last_pass_is_just_the_finish() {
    let mut o = op(OpKind::Profile, vec![Path::closed(rect([10.0, 10.0], 4.0, 4.0, 0.0))]);
    o.side = Side::Outside;
    o.tool.pass_depth = 10.0;
    o.cut_depth = 0.25;
    o.last_pass = true;
    o.last_allowance = 0.05;
    let moves = generate(&o, M, &SHEET, None).unwrap();
    let r = o.tool.dia / 2.0;
    assert!(moves.iter().filter(|m| !m.rapid && m.p[2] < -1e-9).all(|m| (((m.p[0] - 10.0).abs() - 2.0)
        .max(0.0)
        .hypot(((m.p[1] - 10.0).abs() - 2.0).max(0.0))
        - r)
        .abs()
        < 0.02));
}
