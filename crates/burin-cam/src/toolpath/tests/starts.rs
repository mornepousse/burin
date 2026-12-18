//! Tests of starting a cut elsewhere than where it was made to.

use super::*;

/// The straight stretches a cut goes over on its way, without which way round.
fn stretches(cut: &Cut) -> Vec<String> {
    let short = |p: [f64; 3]| format!("{:.4} {:.4} {:.4}", p[0], p[1], p[2]);
    let level = |w: &&[Move]| (w[0].p[2] - w[1].p[2]).abs() < 1e-9 && w[0].p != w[1].p;
    let mut all: Vec<String> = cut.moves.windows(2).filter(level).map(|w| format!("{} to {}", short(w[0].p), short(w[1].p))).collect();
    all.sort();
    all
}

/// A square cut in two depths, started from its other corners: the same square both times, the same
/// way round, and the tool comes down where it starts.
#[test]
fn an_outline_starts_from_any_corner() {
    let mut o = ring_op();
    o.tool.pass_depth = 0.25;
    let cut = cuts_of(&safe(&o), 0).remove(0);
    let starts = cut.other_starts(false);
    assert!(starts.len() >= 4, "{}", starts.len());
    for s in &starts {
        let moved = cut.started(s, false);
        assert_eq!([moved.moves[0].p[0], moved.moves[0].p[1]], s.entry);
        assert_eq!(s.entry, s.exit);
        let end = moved.moves[moved.moves.len() - 1].p;
        assert_eq!([end[0], end[1]], s.exit);
        assert_eq!(stretches(&moved), stretches(&cut));
        let heights = |c: &Cut| c.moves.iter().map(|m| m.p[2]).collect::<Vec<_>>();
        assert_eq!(heights(&moved), heights(&cut));
    }
}

/// Ramps, leads and tabs stay where they were made, and an open line isn't turned round.
#[test]
fn ramps_leads_tabs_and_lines_keep_their_start() {
    let mut ramp = ring_op();
    (ramp.ramp, ramp.ramp_distance) = (true, 1.0);
    let mut tabs = ring_op();
    (tabs.tabs, tabs.tab_count, tabs.tab_length, tabs.tab_thickness) = (true, 4, 0.5, 0.2);
    let mut line = ring_op();
    line.paths = vec![Path::open(vec![[1.0, 1.0], [5.0, 1.0], [5.0, 4.0]])];
    for o in [ramp, tabs, lead_op(Side::Outside), line] {
        for cut in cuts_of(&safe(&o), 0) {
            for strokes in [false, true] {
                assert!(cut.other_starts(strokes).is_empty(), "{:?}", cut.moves);
            }
        }
    }
}

/// A slot's pocket can be cut from its other end, its rings still following without lifting and
/// nothing left behind.
#[test]
fn a_slot_is_cut_from_either_end() {
    let o = pocket_of(vec![Path::closed(rect([5.0, 5.0], 8.0, 1.0875, 0.0))], 0.25, 0.896);
    let moves = safe(&o);
    let cut = cuts_of(&moves, 0).remove(0);
    let starts = cut.other_starts(true);
    assert_eq!(starts.len(), 1, "{:?}", cut.moves.iter().map(|m| m.p).collect::<Vec<_>>());
    assert!((starts[0].entry[0] - cut.moves[0].p[0]).abs() > 5.0);
    let turned = join_cuts([&cut.started(&starts[0], true)], M, SAME_SPOT_MM / 25.4);
    let limits = Limits { m: M, tool: &o.tool, deepest: deepest_allowed(&o, &J), on_model: false };
    assert_eq!(faults(&turned, &limits), Vec::<String>::new());
    assert_eq!(left_in(&o, &turned), Vec::<P>::new());
}

/// Two squares cut through, the second a thin strip to the right of the first: it doesn't start and
/// end beside what the first left, though that is nearest, unless tabs hold it, the cut doesn't go
/// through or the person chose the start.
#[test]
fn a_piece_cut_free_ends_where_the_material_holds_it() {
    let beside = |change: &dyn Fn(&mut Op)| {
        let shapes = [2.0, 4.8].map(|x| Path::closed(rect([x, 5.0], 2.0, 2.0, 0.0))).to_vec();
        let mut o = op(OpKind::Profile, shapes);
        (o.side, o.cut_depth, o.start_at, o.allowance, o.tabs) = (Side::Outside, 0.5, StartAt::Optimize, 0.0, false);
        (o.tool.dia, o.order) = (0.25, Order::AsDrawn);
        change(&mut o);
        let all = cuts_of(&generate(&o, M, &SHEET, None).unwrap(), 0);
        let last = &all[all.len() - 1].moves;
        last[last.len() - 1].p[0] < 4.5
    };
    // True when it ends on the side of the first square.
    assert!(!beside(&|_| {}));
    assert!(beside(&|o| (o.tabs, o.tab_count) = (true, 4)));
    assert!(beside(&|o| o.cut_depth = 0.3));
    assert!(beside(&|o| o.start_at = StartAt::Near(0)) || beside(&|o| o.start_at = StartAt::Near(4)));
}

/// Of the places as well held, the nearest; what is cut inside the piece doesn't count.
#[test]
fn the_best_held_place_is_the_nearest_of_those_as_good() {
    let line = rect([5.0, 5.0], 2.0, 2.0, 0.0);
    let mut held = Held::new(&J);
    let nearest = |held: &Held| held.best_place(&line, 0.25, [0.0, 0.0]).unwrap();
    assert_eq!(nearest(&held), [4.0, 4.0]);
    held.add(rect([4.3, 4.3], 0.2, 0.2, 0.0), 0.25);
    assert_eq!(nearest(&held), [4.0, 4.0]);
    held.add(rect([3.0, 3.0], 1.8, 1.8, 0.0), 0.25);
    assert_ne!(nearest(&held), [4.0, 4.0]);
}

/// With every corner beside something already cut, a piece ends along a side.
#[test]
fn a_piece_ends_along_a_side_when_its_corners_hold_badly() {
    let line = rect([5.0, 5.0], 4.0, 4.0, 0.0);
    let mut held = Held::new(&J);
    for c in [[2.6, 2.6], [7.4, 2.6], [7.4, 7.4], [2.6, 7.4]] {
        held.add(rect(c, 0.6, 0.6, 0.0), 0.25);
    }
    let p = held.best_place(&line, 0.25, [0.0, 0.0]).unwrap();
    assert!(!line.contains(&p) && (p[0] - 3.0).abs().min((p[1] - 3.0).abs()) < 1e-9, "{p:?}");
    let mut o = op(OpKind::Profile, vec![Path::closed(line)]);
    (o.side, o.cut_depth, o.tool.pass_depth) = (Side::On, 0.5, 0.25);
    let cut = cuts_of(&safe(&o), 0).remove(0);
    let moved = cut.started_at_place(p).unwrap();
    let last = moved.moves[moved.moves.len() - 1].p;
    assert_eq!(([last[0], last[1]], last[2]), (p, -0.5));
    let long = |c: &Cut| c.moves.windows(2).map(|w| (w[0].p[0] - w[1].p[0]).hypot(w[0].p[1] - w[1].p[1])).sum::<f64>();
    assert!((long(&moved) - long(&cut)).abs() < 1e-9);
}
