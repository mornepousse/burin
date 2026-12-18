//! Tests of what a ring pocket cuts besides its rings: strokes through what they miss, and clearing after a larger tool.

use super::*;
use burin_geometry::geom::{circle, rect};

/// A band bent round a corner, as a slot for a strip of lights is, wider at the bend.
fn bent_band(width: f64) -> Path {
    let w = width;
    Path::closed(vec![[0.0, 0.0], [40.0, 0.0], [40.0, 30.0], [40.0 - w, 30.0], [40.0 - w, w], [0.0, w]])
}

/// Where a band widens in a bend, too narrow there for a second ring but wider than the first
/// one clears, the tool runs along its middle, out and back; a pocket that's only a
/// ring's width everywhere gets nothing more.
#[test]
fn a_wider_bend_in_a_band_gets_a_stroke_along_its_middle() {
    let r = 3.175 / 2.0;
    let plain = |pts: Vec<P>| {
        let mut o = op(OpKind::Pocket, vec![Path::closed(pts)]);
        o.tool.dia = 3.175;
        o.stepover = 2.96;
        o.cut_depth = 3.0;
        o.tool.pass_depth = 3.0;
        generate(&o, M, &SHEET, None).unwrap().iter().filter(|m| !m.rapid && m.p[2] < 0.0).map(|m| m.p).collect::<Vec<_>>()
    };
    // A strip 6 mm wide: one ring 1.59 mm in clears it all, and nothing runs along the middle.
    let strip = plain(vec![[0.0, 0.0], [40.0, 0.0], [40.0, 6.0], [0.0, 6.0]]);
    assert!(strip.iter().all(|p| (p[1] - 3.0).abs() > 1.0), "only the ring");
    // A square bulge 7 mm wide in its middle: 3.5 mm in, past the 3.18 the ring clears.
    let bulge = plain(vec![[0.0, 0.0], [40.0, 0.0], [40.0, 6.0], [23.5, 6.0], [23.5, 7.0], [16.5, 7.0], [16.5, 6.0], [0.0, 6.0]]);
    let middle: Vec<&[f64; 3]> = bulge.iter().filter(|p| (p[1] - 3.5).abs() < 0.3 && (p[0] - 20.0).abs() < 3.0).collect();
    assert!(!middle.is_empty(), "a stroke along the middle of the bulge");
    let _ = r;
}

#[test]
fn rest_only_pocket_only_cuts_the_wall() {
    let mut o = op(OpKind::Pocket, vec![Path::closed(rect([5.0, 5.0], 3.0, 3.0, 0.0))]);
    o.rest_only = true;
    let cut = cuts(&generate(&o, M, &SHEET, None).unwrap());
    assert!(cut.iter().filter(|p| p[2] < 0.0).all(|p| (p[0] - 5.0).abs().max((p[1] - 5.0).abs()) > 1.3));
}

/// What the ring before leaves and the next ring's reach misses, in a lobe the next ring
/// doesn't go into, is cut along its middle: a slot whose end narrows to a point beyond a
/// round part, with a 94% stepover.
#[test]
fn a_lobe_the_next_ring_misses_is_cut_along_its_middle() {
    // A wide body with a narrow nose at its right: the second ring stays in the body.
    let shape = vec![[0.0, 0.0], [30.0, 0.0], [30.0, 2.0], [45.0, 6.0], [30.0, 10.0], [30.0, 12.0], [0.0, 12.0]];
    let mut o = pocket_of(vec![Path::closed(shape.clone())], 3.175, 0.94);
    o.cut_depth = 1.0;
    let moves = generate(&o, M, &SHEET, None).unwrap();
    let field = Field::build(&o.paths, o.tool.dia, 400).unwrap();
    let r = 3.175 / 2.0;
    // Somewhere in the nose further from the walls than the first ring's reach is reached.
    let reach = |q: P| {
        moves
            .windows(2)
            .filter(|w| !w[1].rapid)
            .any(|w| burin_geometry::geom::dist2_seg(q, [w[0].p[0], w[0].p[1]], [w[1].p[0], w[1].p[1]]) <= r * r * 1.0001)
    };
    let spots: Vec<P> = (0..300).map(|k| [30.0 + k as f64 * 0.05, 6.0]).filter(|q| field.sample(q[0], q[1]) > 2.0 * r + 0.05).collect();
    assert!(!spots.is_empty());
    assert!(spots.iter().all(|q| reach(*q)), "left in the nose: {:?}", spots.iter().find(|q| !reach(**q)));
}

/// A stroke's trip into a corner is made once, though both sides of the loop land on it.
#[test]
fn a_trip_made_twice_is_made_once() {
    let pts = vec![[0.0, 0.0], [0.0, 5.0], [1.0, 6.0], [0.0, 5.0], [1.0, 6.0], [0.0, 5.0], [-1.0, 6.0], [0.0, 5.0]];
    assert_eq!(without_repeats(pts, 0.01), vec![[0.0, 0.0], [0.0, 5.0], [1.0, 6.0], [0.0, 5.0], [-1.0, 6.0], [0.0, 5.0]]);
}

#[test]
fn a_pocket_leaves_nothing_a_tool_could_reach() {
    let star: Vec<P> = (0..10)
        .map(|k| {
            let a = k as f64 / 10.0 * std::f64::consts::TAU;
            let r = if k % 2 == 0 { 30.0 } else { 12.0 };
            [50.0 + r * a.cos(), 50.0 + r * a.sin()]
        })
        .collect();
    let triangle = vec![[0.0, 0.0], [60.0, 0.0], [5.0, 40.0]];
    for (name, path) in
        [("bend", bent_band(5.5)), ("wide bend", bent_band(9.0)), ("star", Path::closed(star)), ("triangle", Path::closed(triangle))]
    {
        for stepover in [0.4, 0.6, 0.9] {
            let o = pocket_of(vec![path.clone()], 3.175, stepover);
            let moves = generate(&o, M, &SHEET, None).unwrap();
            let left = left_in(&o, &moves);
            assert!(left.is_empty(), "{name} at {stepover}: {} spots such as {:?}", left.len(), left.first());
        }
    }
}

#[test]
fn the_spots_cut_stay_clear_of_the_walls_at_every_depth() {
    let mut o = pocket_of(vec![bent_band(9.0)], 3.175, 0.9);
    o.cut_depth = 3.0;
    o.tool.pass_depth = 1.0;
    let moves = generate(&o, M, &SHEET, None).unwrap();
    for m in moves.iter().filter(|m| !m.rapid) {
        let d = distance_to_path([m.p[0], m.p[1]], &o.paths[0]);
        assert!(d >= 3.175 / 2.0 - 0.03, "into the wall at {:?}: {d}", m.p);
        assert!(inside_even_odd(&o.paths, [m.p[0], m.p[1]]));
    }
    assert!(left_in(&o, &moves).is_empty());
    let levels: std::collections::BTreeSet<i64> = moves.iter().filter(|m| !m.rapid).map(|m| (m.p[2] * 100.0).round() as i64).collect();
    assert_eq!(levels.len(), 3, "{levels:?}");
}

#[test]
fn nothing_extra_is_cut_where_the_passes_already_cleared_everything() {
    // A plain square with an ordinary stepover: rings alone, and no plunges added.
    let o = pocket_of(vec![Path::closed(rect([30.0, 30.0], 40.0, 40.0, 0.0))], 3.175, 0.4);
    let field = Field::build_to(&o.paths, o.tool.dia, 900, o.tool.dia / 64.0).unwrap();
    let mut e = Emit { moves: Vec::new(), m: M, project: None, top: 0.0, same_spot: SAME_SPOT_MM };
    let mut level = o.tool.dia / 2.0;
    while !field.contours(level).is_empty() {
        for pts in field.contours(level) {
            e.go_to(pts[0][0], pts[0][1], -1.0);
            walk(&mut e, &pts, true, -1.0, &o, None, None);
        }
        level += step_of(&o);
    }
    let spots = leftovers(&field, o.tool.dia / 2.0, o.tool.dia / 2.0, 0.0, &e.moves);
    assert!(spots.is_empty(), "{spots:?}");
}

#[test]
fn a_pocket_for_the_rest_of_a_larger_tool_adds_nothing() {
    let mut o = pocket_of(vec![bent_band(9.0)], 3.175, 0.9);
    o.rest_only = true;
    let moves = generate(&o, M, &SHEET, None).unwrap();
    let plunges = moves.windows(2).filter(|w| w[0].rapid && !w[1].rapid).count();
    assert_eq!(plunges, 1, "only the wall");
}

#[test]
fn long_slanted_slots_beside_each_other_each_get_a_fine_grid() {
    // Their boxes all overlap, but their lines are far apart.
    let slot = |x: f64| Path::closed(vec![[x, 0.0], [x + 400.0, 300.0], [x + 396.0, 305.0], [x - 4.0, 5.0]]);
    let paths = vec![slot(10.0), slot(50.0), slot(90.0)];
    assert_eq!(regions(&paths, 7.0, true).len(), 3);
    let o = pocket_of(paths, 3.175, 0.9);
    let moves = generate(&o, M, &SHEET, None).unwrap();
    assert!(left_in(&o, &moves).is_empty());
    // An island in the middle of a pocket stays with it, whatever the distance.
    let plate = Path::closed(rect([100.0, 100.0], 180.0, 180.0, 0.0));
    let island = Path::closed(circle([100.0, 100.0], 5.0));
    assert_eq!(regions(&[plate.clone(), island.clone()], 7.0, true).len(), 1);
    let o = pocket_of(vec![plate, island], 3.175, 0.4);
    let moves = generate(&o, M, &SHEET, None).unwrap();
    for m in moves.iter().filter(|m| !m.rapid) {
        assert!((m.p[0] - 100.0).hypot(m.p[1] - 100.0) >= 5.0 + 3.175 / 2.0 - 0.05, "into the island at {:?}", m.p);
    }
}

#[test]
fn even_a_thin_sliver_in_a_bend_is_cleared() {
    // A curved band a little wider than two widths of the tool, passes far apart: what is left
    // between them in the bend is thin, and shows on the real part.
    let curve = |r: f64, a: f64| [50.0 + r * a.cos(), 50.0 + r * a.sin()];
    let mut outline: Vec<P> = (0..=90).map(|k| curve(30.0, k as f64 / 90.0 * std::f64::consts::FRAC_PI_2)).collect();
    outline.extend((0..=90).rev().map(|k| curve(30.0 - 6.6, k as f64 / 90.0 * std::f64::consts::FRAC_PI_2)));
    let o = pocket_of(vec![Path::closed(outline)], 3.175, 0.94);
    let moves = generate(&o, M, &SHEET, None).unwrap();
    let field = Field::build_to(&o.paths, o.tool.dia, 900, o.tool.dia / 64.0).unwrap();
    let cuts: Vec<P> = moves
        .windows(2)
        .filter(|w| !w[1].rapid)
        .flat_map(|w| {
            let (a, b) = (w[0].p, w[1].p);
            let n = (((b[0] - a[0]).hypot(b[1] - a[1]) / 0.1).ceil() as usize).max(1);
            (0..=n).map(move |k| {
                let t = k as f64 / n as f64;
                [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
            })
        })
        .collect();
    // The middle of the band, all along it: the tool's edge passed over each point.
    for k in 12..78 {
        let p = curve(30.0 - 3.3, k as f64 / 90.0 * std::f64::consts::FRAC_PI_2);
        assert!(field.sample(p[0], p[1]) > 3.0);
        let nearest = cuts.iter().map(|c| (c[0] - p[0]).hypot(c[1] - p[1])).fold(f64::MAX, f64::min);
        assert!(nearest <= 3.175 / 2.0 + 0.03, "{p:?} is {nearest} from any pass");
    }
}

#[test]
fn the_small_tool_clears_what_the_large_one_could_not_reach() {
    // A wide room with a narrow slot off it: 0.5 wide, too narrow for a 1 inch tool, wide
    // enough for a quarter inch tool to need more than its wall pass.
    let shape = Path::closed(vec![[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [2.25, 4.0], [2.25, 7.0], [1.75, 7.0], [1.75, 4.0], [0.0, 4.0]]);
    let mut o = op(OpKind::Pocket, vec![shape]);
    o.tool.dia = 0.125;
    o.rest_only = true;
    let mut big = o.tool.clone();
    big.dia = 1.0;
    o.clearance_tool = Some(big);
    let with_rest = generate(&o, M, &SHEET, None).unwrap().to_vec();
    o.clearance_tool = None;
    let wall_only = generate(&o, M, &SHEET, None).unwrap().to_vec();
    // The slot's middle line: the wall pass alone stays 0.0625 from the walls and can't reach it.
    let near_mid = |moves: &[Move]| moves.iter().any(|m| !m.rapid && (m.p[0] - 2.0).abs() < 0.12 && m.p[1] > 4.8 && m.p[1] < 6.5);
    assert!(!near_mid(&wall_only));
    assert!(near_mid(&with_rest), "the slot is cleared");
    // The open room, which the large tool reaches, isn't cut again in its middle.
    assert!(!with_rest.iter().any(|m| !m.rapid && (m.p[0] - 2.0).abs() < 0.5 && (m.p[1] - 2.0).abs() < 0.5));
}

/// Several clearing tools, largest first: each smaller one clears only what the one before it
/// couldn't reach, and the toolpath's own tool only what the smallest couldn't.
#[test]
fn a_chain_of_clearing_tools_leaves_each_only_what_the_one_before_missed() {
    let shape = Path::closed(vec![[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [2.25, 4.0], [2.25, 7.0], [1.75, 7.0], [1.75, 4.0], [0.0, 4.0]]);
    let mut o = op(OpKind::Pocket, vec![shape]);
    o.tool.dia = 0.125;
    let tool = |dia: f64| Tool { dia, ..o.tool.clone() };
    // Out of order, one too big, one smaller than the toolpath's own tool, one twice.
    o.clearance_tool = Some(tool(1.0));
    o.more_clearance = vec![tool(0.0625), tool(0.375), tool(1.5), tool(0.375)];
    let chain: Vec<f64> = o.clearing_chain().iter().map(|t| t.dia).collect();
    assert_eq!(chain, vec![1.0, 0.375], "largest first, only those in between");
    assert_eq!(o.last_clearance().map(|t| t.dia), Some(0.375));
    // The middle tool, after the big one: it clears the slot. A cut runs along the slot's
    // middle when a cutting move near x = 2 passes through its middle stretch.
    let near_mid = |moves: &[Move]| {
        moves.windows(2).any(|w| {
            let (p, q) = (w[0].p, w[1].p);
            !w[1].rapid
                && q[2] < 0.0
                && (p[0] - 2.0).abs() < 0.12
                && (q[0] - 2.0).abs() < 0.12
                && p[1].min(q[1]) < 6.5
                && p[1].max(q[1]) > 4.8
        })
    };
    let mut middle = o.clone();
    (middle.tool, middle.clearance_tool, middle.more_clearance, middle.rest_only) = (tool(0.375), Some(tool(1.0)), Vec::new(), true);
    assert!(near_mid(&generate(&middle, M, &SHEET, None).unwrap()), "the middle tool clears the slot");
    // The toolpath's own tool after both: the slot is already cleared, so only its wall.
    o.rest_only = true;
    assert!(!near_mid(&generate(&o, M, &SHEET, None).unwrap()), "the small tool leaves the slot's middle alone");
    // With only the big one before it, the small tool would clear the slot itself.
    o.more_clearance.clear();
    assert!(near_mid(&generate(&o, M, &SHEET, None).unwrap()));
}
