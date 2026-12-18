//! Tests of drilling: depth, pecks, the fast way down, the order of holes.

use super::*;
use burin_geometry::geom::{circle, rect};

/// How many moves of each kind (cut, fast, plunge, lift, join) a toolpath has.
fn kinds_of(moves: &[Move]) -> [usize; 5] {
    let mut count = [0; 5];
    for w in moves.windows(2) {
        count[move_kind(w[0].p, &w[1]) as usize] += 1;
    }
    count
}

#[test]
fn drill_goes_to_centres_at_depth() {
    let o = op(OpKind::Drill, vec![Path::closed(circle([2.0, 3.0], 0.2)), Path::closed(circle([7.0, 8.0], 0.2))]);
    let cut = cuts(&generate(&o, M, &SHEET, None).unwrap());
    assert_eq!(cut.len(), 2);
    assert!((cut[0][0] - 2.0).abs() < 1e-6 && (cut[0][2] + 0.5).abs() < 1e-9);
    assert!((cut[1][1] - 8.0).abs() < 1e-6);
}

/// Each hole is reached by a fast move down to the plunge gap above the top, as in the saved
/// jobs; only from there does the tool drill at its plunge rate.
#[test]
fn drill_comes_down_fast_to_the_plunge_gap() {
    let m = M.with_safe_z(1.0).with_home([0.0, 0.0, 1.0]).with_plunge_gap(0.05);
    // With a retract gap the tool lifts only that much between pecks; without one it leaves the hole.
    for (peck, retract) in [(false, 0.1), (true, 0.1), (true, 0.0)] {
        let mut o = op(OpKind::Drill, vec![Path::closed(circle([2.0, 3.0], 0.2)), Path::closed(circle([7.0, 8.0], 0.2))]);
        o.peck = peck;
        o.retract_gap = retract;
        o.tool.pass_depth = 0.2;
        let moves = generate(&o, m, &SHEET, None).unwrap();
        // No hole is drilled at the plunge rate from the safe height.
        assert!(moves.windows(2).all(|w| w[1].rapid || w[0].p[2] < 1.0 - 1e-9), "peck {peck}: a slow move from the safe height");
        assert!(
            moves.windows(2).any(|w| w[0].rapid && !w[1].rapid && (w[0].p[2] - 0.05).abs() < 1e-9),
            "peck {peck}: drills from the plunge gap"
        );
    }
}

#[test]
fn peck_drilling_goes_down_in_steps_with_dwell_in_the_file() {
    let mut o = op(OpKind::Drill, vec![Path::closed(circle([2.0, 3.0], 0.2))]);
    o.peck = true;
    o.retract_gap = 0.05;
    o.dwell = 0.5;
    let moves = generate(&o, M, &SHEET, None).unwrap();
    let zs: Vec<f64> = cuts(&moves).iter().map(|p| p[2]).collect();
    assert_eq!(zs, vec![-0.125, -0.25, -0.375, -0.5]);
    let text = gcode(
        &[PostPath { name: "d", tool: &o.tool, moves: &moves, dwell: o.dwell, steps: None, notes: "", slow: None }],
        &PostSettings {
            inches: true,
            job_metric: false,
            origin: [0.0, 0.0],
            z_shift: 0.0,
            scale: 1.0,
            arcs: None,
            blend: None,
            home: M.home(),
            spin_up: 0.0,
        },
    );
    assert_eq!(text.matches("G4 P0.50").count(), 4, "{text}");
}

#[test]
fn peck_depths_round_to_the_nearest_count_and_share_evenly() {
    assert_eq!(peck_depths(0.0, 10.0, 5.0), [-5.0, -10.0]);
    // 10.4 / 5 rounds to 2, but what's left is over 1% of a peck, so one more.
    assert_eq!(peck_depths(0.0, 10.4, 5.0).len(), 3);
    // 12.6 / 5 rounds up to 3, so nothing is left.
    assert_eq!(peck_depths(0.0, 12.6, 5.0).len(), 3);
    // Measured from the start depth.
    assert_eq!(peck_depths(2.0, 6.0, 2.0), [-4.0, -6.0]);
}

/// Holes with no order ticked are drilled in the order the toolpath names: left to right here.
#[test]
fn holes_are_drilled_left_to_right_when_that_is_the_order() {
    let centres = [[8.0, 2.0], [2.0, 8.0], [5.0, 1.0], [3.0, 3.0], [9.0, 9.0]];
    let mut o = op(OpKind::Drill, centres.iter().map(|c| Path::closed(circle(*c, 0.2))).collect());
    (o.order_choices, o.order) = (None, Order::LeftToRight);
    let xs: Vec<f64> = cuts(&safe(&o)).iter().map(|p| p[0]).collect();
    assert_eq!(xs.len(), 5);
    assert!(xs.windows(2).all(|w| w[0] < w[1]), "{xs:?}");
    // As drawn keeps the order they were picked in.
    o.order = Order::AsDrawn;
    let drawn: Vec<f64> = cuts(&safe(&o)).iter().map(|p| p[0]).collect();
    assert!(drawn.iter().zip(centres).all(|(x, c)| (x - c[0]).abs() < 1e-9), "{drawn:?}");
}

/// Merged into one, a peck drill still lifts fast between its pecks, whether it lifts by a gap,
/// back to the start depth, or out of the hole: no move goes up at the cutting rate, and the
/// cutting moves are the ones the toolpath had on its own.
#[test]
fn merged_peck_drilling_still_lifts_fast() {
    let holes = || vec![Path::closed(circle([2.0, 3.0], 0.2)), Path::closed(circle([7.0, 8.0], 0.2))];
    let ways = [
        (OrderChoices::default(), true),
        (OrderChoices::default(), false),
        (OrderChoices { selection: true, left_to_right: false, bottom_to_top: false, grid: false, shortest: false }, false),
        (OrderChoices { selection: false, left_to_right: true, bottom_to_top: false, grid: false, shortest: false }, true),
        (OrderChoices { selection: false, left_to_right: false, bottom_to_top: true, grid: false, shortest: false }, false),
        (OrderChoices { selection: false, left_to_right: false, bottom_to_top: false, grid: true, shortest: false }, false),
        (OrderChoices { selection: false, left_to_right: false, bottom_to_top: false, grid: false, shortest: true }, false),
    ];
    for (gap, to_start) in [(0.05, false), (0.05, true), (0.0, false)] {
        let mut o = op(OpKind::Drill, holes());
        (o.peck, o.retract_gap, o.retract_to_start, o.tool.pass_depth) = (true, gap, to_start, 0.125);
        let alone = safe(&o);
        let ring = safe(&op(OpKind::Profile, vec![Path::closed(rect([5.0, 5.0], 2.0, 2.0, 0.0))]));
        for (choices, by_part) in ways {
            let said = format!("gap {gap}, to the start {to_start}, {choices:?}, by part {by_part}");
            for lists in [vec![alone.as_slice()], vec![ring.as_slice(), alone.as_slice()]] {
                let merged = merged_moves(&lists, choices, by_part, M, false);
                let slow_lift = merged.windows(2).find(|w| !w[1].rapid && w[1].p[2] > w[0].p[2] + 1e-9 && w[0].p[..2] == w[1].p[..2]);
                assert!(slow_lift.is_none(), "{said}: lifts at the cutting rate, {slow_lift:?}");
                let (before, after) =
                    (lists.iter().fold([0; 5], |sum, l| std::array::from_fn(|k| sum[k] + kinds_of(l)[k])), kinds_of(&merged));
                for kind in [MoveKind::Cut, MoveKind::Plunge, MoveKind::Join] {
                    assert_eq!(after[kind as usize], before[kind as usize], "{said}: how many moves are a {kind:?}");
                }
                let limits = Limits { m: M, tool: &o.tool, deepest: 0.5, on_model: false };
                let found = faults(&merged, &limits);
                assert_eq!(found, Vec::<String>::new(), "{said}");
                // Each hole is still drilled from the top down, a peck at a time.
                for centre in [[2.0, 3.0], [7.0, 8.0]] {
                    let depths: Vec<f64> = cuts(&merged).iter().filter(|p| p[..2] == centre).map(|p| p[2]).collect();
                    assert_eq!(depths, [-0.125, -0.25, -0.375, -0.5], "{said}: the pecks at {centre:?}");
                }
            }
        }
    }
}
