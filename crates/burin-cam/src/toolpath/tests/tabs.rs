//! Tests of the tabs that hold a part.

use super::*;
use burin_geometry::geom::{circle, rect};

fn in_a_tab(p: &[f64; 3], o: &Op) -> bool {
    // Below the tab's top at a place that is meant to stay standing.
    p[2] < -(o.cut_depth - o.tab_thickness) - 1e-9
}

#[test]
fn tabs_leave_material_at_the_right_height() {
    let mut o = op(OpKind::Profile, vec![Path::closed(circle([5.0, 5.0], 2.0))]);
    o.tabs = true;
    o.tab_thickness = 0.125;
    let cut = cuts(&generate(&o, M, &SHEET, None).unwrap());
    let at_tab = cut.iter().filter(|p| (p[2] + 0.375).abs() < 1e-9).count();
    let at_full = cut.iter().filter(|p| (p[2] + 0.5).abs() < 1e-9).count();
    assert!(at_tab > 4, "tab tops cut at depth minus thickness ({at_tab})");
    assert!(at_full > 4, "the rest reaches full depth ({at_full})");
}

/// Tabs spread evenly from the middle of a side would sit on the corners: they move to the
/// sides, clear of the corners; on a circle there is no corner to avoid and they stay.
#[test]
fn spread_tabs_keep_off_corners_and_curves() {
    let square = vec![[5.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0], [0.0, 0.0]];
    let even = [5.0, 15.0, 25.0, 35.0];
    let moved = off_corners(&square, 40.0, &even, 1.0, 1.0);
    assert_eq!(moved.len(), 4);
    // Every corner is at a multiple of 10 from 5: each tab is 1.5 at least from one.
    for s in &moved {
        let from_corner = ((s - 5.0).rem_euclid(10.0)).min(10.0 - (s - 5.0).rem_euclid(10.0));
        assert!(from_corner >= 1.5 - 1e-9, "{s} is {from_corner} from a corner: {moved:?}");
    }
    // Each stays near where it was meant to be, and no two together.
    for (s, want) in moved.iter().zip(even) {
        assert!((s - want).abs() <= 1.5 + 1e-9, "{s} vs {want}");
    }
    let circle: Vec<P> = (0..72)
        .map(|k| {
            let a = k as f64 * std::f64::consts::TAU / 72.0;
            [5.0 * a.cos(), 5.0 * a.sin()]
        })
        .collect();
    let round = std::f64::consts::TAU * 5.0;
    let spots = [round / 8.0, round * 3.0 / 8.0];
    assert_eq!(off_corners(&circle, round, &spots, 0.5, 0.25), spots.to_vec(), "a circle keeps them");
}

#[test]
fn a_tab_keeps_its_whole_length_after_the_width_of_the_tool() {
    let mut o = ring_op();
    o.start_at = StartAt::Keep;
    o.cut_depth = 0.5;
    o.tabs = true;
    o.tab_count = 4;
    o.tab_length = 0.5;
    o.tab_thickness = 0.1;
    let moves = generate(&o, M, &SHEET, None).unwrap();
    let top = -(o.cut_depth - o.tab_thickness);
    // The lengths the tool travels at the top of a tab.
    let (mut spans, mut run) = (Vec::new(), 0.0);
    for w in moves.windows(2) {
        if !w[1].rapid && (w[0].p[2] - top).abs() < 1e-9 && (w[1].p[2] - top).abs() < 1e-9 {
            run += (w[0].p[0] - w[1].p[0]).hypot(w[0].p[1] - w[1].p[1]);
        } else {
            if run > 0.0 {
                spans.push(run);
            }
            run = 0.0;
        }
    }
    assert_eq!(spans.len(), 4, "{spans:?}");
    for s in &spans {
        assert!((s - (o.tab_length + o.tool.dia)).abs() < 1e-6, "{spans:?}");
    }
}

#[test]
fn ramps_and_overcuts_leave_the_tabs_standing() {
    for kind in [RampKind::Smooth, RampKind::ZigZag, RampKind::Spiral] {
        let mut o = ring_op();
        o.start_at = StartAt::Keep;
        o.cut_depth = 0.5;
        o.tabs = true;
        o.tab_count = 4;
        o.tab_length = 0.5;
        o.tab_thickness = 0.1;
        o.ramp = true;
        o.ramp_kind = kind;
        o.ramp_distance = 100.0;
        o.overcut = 100.0;
        let c = cuts(&generate(&o, M, &SHEET, None).unwrap());
        // A square of 4 from its corner, with a tab in the middle of each side.
        let spot = |p: &[f64; 3]| {
            let (dx, dy) = ((p[0] - 5.0).abs(), (p[1] - 5.0).abs());
            (dx.max(dy) - 2.0).abs() < 1e-6 && dx.min(dy) < 0.25 - 1e-6
        };
        let bad: Vec<_> = c.iter().filter(|p| spot(p) && in_a_tab(p, &o)).collect();
        assert!(bad.is_empty(), "{kind:?} went through a tab: {bad:?}");
        assert!(c.iter().any(|p| (p[2] + 0.5).abs() < 1e-9), "{kind:?} still reaches full depth");
    }
}

/// Tabs put on the drawing stand where they were put, centred on the loop at the place
/// nearest each, tab length plus the tool's width long; a loop starting on one comes down
/// only to its top there.
#[test]
fn tabs_put_on_the_drawing_stand_where_they_were_put() {
    let mut o = ring_op();
    o.start_at = StartAt::Keep;
    o.cut_depth = 0.5;
    o.tabs = true;
    o.tab_length = 0.5;
    o.tab_thickness = 0.1;
    o.tab_spots = vec![[5.0, 3.0], [3.0, 3.2]];
    let c = cuts(&generate(&o, M, &SHEET, None).unwrap());
    let up: Vec<&[f64; 3]> = c.iter().filter(|p| (p[2] + 0.4).abs() < 1e-9).collect();
    assert!(!up.is_empty());
    let tab_reach = o.tab_length + o.tool.dia;
    for p in &up {
        let near_first = (p[1] - 3.0).abs() < 1e-9 && (p[0] - 5.0).abs() <= tab_reach / 2.0 + 1e-9;
        let near_second = (p[0] - 3.0).abs() < 1e-9 && (p[1] - 3.2).abs() <= tab_reach / 2.0 + 1e-9
            || (p[1] - 3.0).abs() < 1e-9 && p[0] <= 3.0 + tab_reach / 2.0;
        assert!(near_first || near_second, "up at {p:?}, away from the tabs put");
    }
    // Down to full depth elsewhere.
    assert!(c.iter().any(|p| (p[2] + 0.5).abs() < 1e-9 && (p[1] - 7.0).abs() < 1e-9));
}

/// Tabs go with their shapes: moved, a tab stays at the same place along its shape; with
/// more points, at the same share of the way round.
#[test]
fn tabs_go_where_their_shapes_go() {
    let square = Path::closed(vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]]);
    let moved = Path::closed(square.pts.iter().map(|q| [q[0] + 5.0, q[1] * 2.0]).collect());
    let tabs = carry_tabs(std::slice::from_ref(&square), &[moved], &[[10.0, 4.0], [3.0, 0.0]]);
    assert!((tabs[0][0] - 15.0).abs() < 1e-9 && (tabs[0][1] - 8.0).abs() < 1e-9, "{tabs:?}");
    assert!((tabs[1][0] - 8.0).abs() < 1e-9 && tabs[1][1].abs() < 1e-9, "{tabs:?}");
    // Drawn again with a point more: a quarter of the way round stays a quarter of the way.
    let more = Path::closed(vec![[0.0, 0.0], [5.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]]);
    let tabs = carry_tabs(&[square], &[more], &[[10.0, 0.0]]);
    assert!((tabs[0][0] - 10.0).abs() < 1e-9 && tabs[0][1].abs() < 1e-9, "{tabs:?}");
}

/// Tabs not moved off the corners are spaced evenly round the loop from its start.
#[test]
fn tabs_left_where_they_fall_are_evenly_spaced() {
    let mut o = op(OpKind::Profile, vec![Path::closed(rect([5.0, 5.0], 4.0, 4.0, 0.0))]);
    (o.tool.pass_depth, o.tabs, o.tab_count, o.tab_length, o.tab_thickness, o.tabs_off_corners) = (10.0, true, 4, 0.3, 0.125, false);
    let even = cuts(&safe(&o));
    let on_tab = |c: &[[f64; 3]]| c.iter().filter(|p| (p[2] + 0.375).abs() < 1e-9).map(|p| [p[0], p[1]]).collect::<Vec<P>>();
    // Each tab top is a stretch at the tab's height: its two ends.
    let tops = on_tab(&even);
    assert_eq!(tops.len(), 8, "four tabs: {tops:?}");
    let middles: Vec<P> = tops.chunks(2).map(|t| [(t[0][0] + t[1][0]) / 2.0, (t[0][1] + t[1][1]) / 2.0]).collect();
    // A quarter of the way round a square loop is a quarter turn about its middle: each tab's
    // middle, turned a quarter turn, falls on another's.
    for m in &middles {
        let turned = [5.0 - (m[1] - 5.0), 5.0 + (m[0] - 5.0)];
        assert!(middles.iter().any(|q| (q[0] - turned[0]).hypot(q[1] - turned[1]) < 0.02), "{middles:?}");
    }
    let lowest = even.iter().map(|p| p[2]).fold(0.0, f64::min);
    assert!((lowest + 0.5).abs() < 1e-9, "full depth between the tabs");
}
