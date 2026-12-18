//! Tests of ring pockets: the rings, their corners, their order, staying down.

use super::*;
use burin_geometry::geom::{circle, rect};

#[test]
fn pocket_covers_the_middle_and_keeps_off_the_wall() {
    let o = op(OpKind::Pocket, vec![Path::closed(rect([5.0, 5.0], 3.0, 3.0, 0.0))]);
    let cut = cuts(&generate(&o, M, &SHEET, None).unwrap());
    let d_centre = cut.iter().filter(|p| p[2] < 0.0).map(|p| (p[0] - 5.0).abs().max((p[1] - 5.0).abs())).fold(9.0, f64::min);
    assert!(d_centre < 0.2, "gets near the centre ({d_centre})");
    for p in cut.iter().filter(|p| p[2] < 0.0) {
        assert!((p[0] - 5.0).abs() < 1.38 && (p[1] - 5.0).abs() < 1.38, "{p:?}");
    }
}

/// A hole exactly as wide as the tool is still cut by a pocket (a tiny
/// circle round its middle, from a saved test job), though no ring a radius in fits.
#[test]
fn a_pocket_cuts_a_hole_just_as_wide_as_the_tool() {
    let mut o = op(OpKind::Pocket, vec![Path::closed(circle([5.0, 5.0], 0.0))]);
    let r = o.tool.dia / 2.0;
    o.paths = vec![Path::closed(circle([5.0, 5.0], r))];
    let cuts: Vec<[f64; 3]> = generate(&o, M, &SHEET, None).unwrap().iter().filter(|m| !m.rapid && m.p[2] < 0.0).map(|m| m.p).collect();
    assert!(!cuts.is_empty(), "the hole is cut");
    assert!(cuts.iter().all(|p| (p[0] - 5.0).hypot(p[1] - 5.0) < r * 0.05), "in its middle");
    // A hole a little narrower than the tool isn't: nothing fits.
    o.paths = vec![Path::closed(circle([5.0, 5.0], r * 0.9))];
    assert!(generate(&o, M, &SHEET, None).is_err());
}

/// A round pocket whose last ring leaves its middle uncut, more than the tool's radius past the
/// ring, is cleared by a plunge in the middle once all the rings are cut, as the saved
/// connector pockets have (a 25 mm hole, a 3.175 mm tool, rings 2.96 mm apart: the rings
/// from the inside out in one go, then a lift and a plunge in the middle).
#[test]
fn a_round_pocket_ends_with_a_plunge_in_its_middle() {
    let mut o = op(OpKind::Pocket, vec![Path::closed(circle([20.0, 20.0], 12.5))]);
    o.tool.dia = 3.175;
    o.stepover = 2.96;
    o.cut_depth = 3.0;
    o.tool.pass_depth = 3.0;
    let moves = generate(&o, M, &SHEET, None).unwrap();
    let cuts: Vec<&Move> = moves.iter().filter(|m| m.p[2] < 0.0).collect();
    let last = cuts.last().unwrap();
    assert!((last.p[0] - 20.0).hypot(last.p[1] - 20.0) < 0.1, "it ends in the middle: {:?}", last.p);
    // Reached by a lift: the move down into the middle comes straight from above it.
    let down = moves
        .iter()
        .position(|m| std::ptr::eq(m, *cuts.iter().rev().find(|m| (m.p[0] - 20.0).hypot(m.p[1] - 20.0) < 0.1 && !m.rapid).unwrap()))
        .unwrap();
    assert!(moves[..down].iter().rev().take_while(|m| !m.rapid).all(|m| (m.p[0] - 20.0).hypot(m.p[1] - 20.0) < 0.1), "a plunge of its own");
    // The rings come first and cut nothing near the middle.
    let first = cuts.first().unwrap();
    assert!((first.p[0] - 20.0).hypot(first.p[1] - 20.0) > 1.0, "a ring first: {:?}", first.p);
}

/// A pocket in several depths: each depth after the first starts without lifting, the way
/// to its start running through what the depth above cleared; asked not to, it lifts.
#[test]
fn a_pocket_stays_down_from_one_depth_to_the_next() {
    let mut o = op(OpKind::Pocket, vec![Path::closed(rect([5.0, 5.0], 3.0, 3.0, 0.0))]);
    o.cut_depth = 0.375;
    o.tool.pass_depth = 0.125;
    let lifts = |o: &Op| {
        let moves = generate(o, M, &SHEET, None).unwrap();
        moves.windows(2).filter(|w| w[1].rapid && w[1].p[2] > w[0].p[2] + 1e-9 && w[0].p[2] < 0.0).count()
    };
    o.fewer_lifts = false;
    let before = lifts(&o);
    o.fewer_lifts = true;
    let after = lifts(&o);
    assert!(after + 2 <= before, "two lifts fewer for three depths: {after} vs {before}");
    // Every depth still reaches the bottom.
    let lowest = cuts(&generate(&o, M, &SHEET, None).unwrap()).iter().map(|p| p[2]).fold(0.0, f64::min);
    assert!((lowest + 0.375).abs() < 1e-9, "{lowest}");
}

/// A long curved strip, like a groove for an LED ribbon: Burin goes on from ring to ring along
/// the walls where a lift and a plunge back down might otherwise come, so it may lift less, but
/// every move at depth keeps the tool's radius from the walls.
#[test]
fn a_curved_strip_pocket_keeps_off_the_walls_and_lifts_once_per_depth() {
    let (c, outer, inner) = ([5.0, 1.0], 4.0, 3.0);
    let mut pts: Vec<P> = (0..=72)
        .map(|i| {
            let a = std::f64::consts::PI * i as f64 / 72.0;
            [c[0] + outer * a.cos(), c[1] + outer * a.sin()]
        })
        .collect();
    pts.extend((0..=72).rev().map(|i| {
        let a = std::f64::consts::PI * i as f64 / 72.0;
        [c[0] + inner * a.cos(), c[1] + inner * a.sin()]
    }));
    let strip = Path::closed(pts);
    let o = op(OpKind::Pocket, vec![strip.clone()]);
    let m = generate(&o, M, &SHEET, None).unwrap();
    let r = o.tool.dia / 2.0;
    let walls: Vec<(P, P)> = (0..strip.pts.len()).map(|i| (strip.pts[i], strip.pts[(i + 1) % strip.pts.len()])).collect();
    let mut closest = f64::MAX;
    for w in m.windows(2).filter(|w| !w[1].rapid && w[1].p[2] < 0.0) {
        let n = ((w[0].p[0] - w[1].p[0]).hypot(w[0].p[1] - w[1].p[1]) / 0.01).ceil().max(1.0) as usize;
        for k in 0..=n {
            let f = k as f64 / n as f64;
            let q = [w[0].p[0] + (w[1].p[0] - w[0].p[0]) * f, w[0].p[1] + (w[1].p[1] - w[0].p[1]) * f];
            assert!(burin_geometry::geom::inside_even_odd([&strip], q), "{q:?} left the strip");
            closest = walls.iter().map(|(a, b)| burin_geometry::geom::dist2_seg(q, *a, *b)).fold(closest, f64::min);
        }
    }
    assert!(closest.sqrt() > r - 0.001, "came within {:.4} of a wall, radius {r}", closest.sqrt());
    let mut depths: Vec<f64> = m.iter().filter(|m| !m.rapid && m.p[2] < 0.0).map(|m| m.p[2]).collect();
    depths.sort_by(f64::total_cmp);
    depths.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    let lifts = m.windows(2).filter(|w| w[1].rapid && !w[0].rapid).count();
    assert!(lifts <= depths.len(), "{lifts} lifts over {} depths", depths.len());
}

/// After the rings, the corners they left are cut without lifting: across the cleared floor,
/// never closer to a wall than the tool's radius, and only one lift per pocket and depth.
#[test]
fn ring_pockets_finish_a_branch_before_lifting_to_the_next() {
    // Two squares joined by a neck: inside, the rings split in two. Cut level by level the tool
    // would lift at every level to cross the neck; branch by branch, once per depth.
    let shape = Path::closed(vec![
        [0.0, 0.0],
        [30.0, 0.0],
        [30.0, 12.5],
        [40.0, 12.5],
        [40.0, 0.0],
        [70.0, 0.0],
        [70.0, 30.0],
        [40.0, 30.0],
        [40.0, 17.5],
        [30.0, 17.5],
        [30.0, 30.0],
        [0.0, 30.0],
    ]);
    let o = op(OpKind::Pocket, vec![shape]);
    let m = generate(&o, M, &SHEET, None).unwrap();
    let radius = o.tool.dia / 2.0;
    let field = Field::build(&o.paths, o.tool.dia, 400).unwrap();
    let mut levels: Vec<f64> = m.iter().filter(|x| !x.rapid && x.p[2] < -1e-9).map(|x| x.p[2]).collect();
    levels.sort_by(|a, b| a.total_cmp(b));
    levels.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    for i in 1..m.len() {
        if !m[i].rapid && !m[i - 1].rapid && (m[i].p[2] - m[i - 1].p[2]).abs() < 1e-9 {
            let q = [(m[i - 1].p[0] + m[i].p[0]) / 2.0, (m[i - 1].p[1] + m[i].p[1]) / 2.0];
            assert!(field.sample(q[0], q[1]) >= radius - 2.0 * field.cell, "{q:?} is {} from a wall", field.sample(q[0], q[1]));
        }
    }
    let lifts = m.windows(2).filter(|w| w[1].rapid && !w[0].rapid).count();
    assert!(lifts <= 2 * levels.len(), "{lifts} lifts for {} depths", levels.len());
}

#[test]
fn ring_pockets_reach_their_corners_without_lifting() {
    // A long thin triangle and an L: their sharp corners are where rings leave something.
    let shapes = vec![
        Path::closed(vec![[0.0, 0.0], [5.0, 0.0], [0.0, 2.2]]),
        Path::closed(vec![[6.0, 0.0], [9.5, 0.0], [9.5, 1.1], [7.2, 1.1], [7.2, 4.0], [6.0, 4.0]]),
    ];
    let mut o = op(OpKind::Pocket, shapes);
    // A wide stepover leaves the corners between rings.
    o.stepover = o.tool.dia * 0.85;
    let m = generate(&o, M, &SHEET, None).unwrap();
    let radius = o.tool.dia / 2.0;
    let field = Field::build(&o.paths, o.tool.dia, 400).unwrap();
    let mut levels: Vec<f64> = m.iter().filter(|x| !x.rapid && x.p[2] < -1e-9).map(|x| x.p[2]).collect();
    levels.sort_by(|a, b| a.total_cmp(b));
    levels.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    // Every cut at one depth, corners included, keeps the tool off the walls.
    for i in 1..m.len() {
        if !m[i].rapid && (m[i].p[2] - m[i - 1].p[2]).abs() < 1e-9 && m[i].p[2] < -1e-9 {
            for k in 0..=20 {
                let t = k as f64 / 20.0;
                let q = [m[i - 1].p[0] + (m[i].p[0] - m[i - 1].p[0]) * t, m[i - 1].p[1] + (m[i].p[1] - m[i - 1].p[1]) * t];
                assert!(field.sample(q[0], q[1]) >= radius - 2.0 * field.cell, "{q:?} is {} from a wall", field.sample(q[0], q[1]));
            }
        }
    }
    let lifts = m.windows(2).filter(|w| w[1].rapid && !w[0].rapid).count();
    // Per depth: the L lifts once, to go on; the triangle twice, as its innermost ring is a
    // single point the rings go on from with a lift. None is for the corners.
    assert!(lifts <= 3 * levels.len(), "{lifts} lifts");
}

#[test]
fn a_long_slot_barely_wider_than_the_tool_is_still_cut() {
    let slot = Path::closed(rect([50.0, 400.0], 3.3, 513.0, 0.0));
    let far = Path::closed(rect([190.0, 900.0], 3.3, 513.0, 0.0));
    let mut o = op(OpKind::Pocket, vec![slot, far]);
    o.tool.dia = 3.125;
    o.tool.pass_depth = 100.0;
    o.cut_depth = 3.0;
    let c = cuts(&generate(&o, M, &SHEET, None).unwrap());
    for (x, y) in [(50.0, 400.0), (190.0, 900.0)] {
        let along: Vec<_> = c.iter().filter(|p| (p[0] - x).abs() < 0.2).collect();
        let top = along.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
        let bottom = along.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
        assert!((top - (y + 256.5 - 3.125 / 2.0)).abs() < 0.2, "{top} for the slot at {x}");
        assert!((bottom - (y - 256.5 + 3.125 / 2.0)).abs() < 0.2, "{bottom} for the slot at {x}");
    }
}

/// A round pocket's last ring, a few tenths across at its middle, is still cut:
/// the saved lock pockets, a 29 mm hole with a 3.175 mm tool at 40%, end with a circle of
/// 0.2125 mm round the middle.
#[test]
fn a_round_pocket_ends_with_its_small_middle_ring() {
    let c = [50.0, 50.0];
    let ring: Vec<P> = (0..256)
        .map(|k| {
            let a = std::f64::consts::TAU * k as f64 / 256.0;
            [c[0] + 14.5 * a.cos(), c[1] + 14.5 * a.sin()]
        })
        .collect();
    let o = pocket_of(vec![Path::closed(ring)], 3.175, 0.4);
    let moves = generate(&o, M, &SHEET, None).unwrap();
    let near: Vec<f64> =
        moves.iter().filter(|m| !m.rapid && m.p[2] < -1e-6).map(|m| (m.p[0] - c[0]).hypot(m.p[1] - c[1])).filter(|d| *d < 1.0).collect();
    assert!(near.iter().any(|d| (d - 0.2125).abs() < 0.03), "no ring 0.21 from the middle: {:?}", &near[..near.len().min(8)]);
}

/// A round hole hardly wider than the tool, pocketed: its one ring, the tool's radius in, is
/// the whole pocket and is cut (the saved lock pockets: a 3.6 mm hole, a 3.175 mm tool, a
/// circle of 0.21 mm at each depth).
#[test]
fn a_hole_hardly_wider_than_the_tool_gets_its_one_ring() {
    let c = [20.0, 20.0];
    let ring: Vec<P> = (0..64)
        .map(|k| {
            let a = std::f64::consts::TAU * k as f64 / 64.0;
            [c[0] + 1.8 * a.cos(), c[1] + 1.8 * a.sin()]
        })
        .collect();
    let o = pocket_of(vec![Path::closed(ring)], 3.175, 0.4);
    let moves = generate(&o, M, &SHEET, None).unwrap();
    let cut: Vec<[f64; 3]> = moves.iter().filter(|m| !m.rapid && m.p[2] < -1e-6).map(|m| m.p).collect();
    let far = cut.iter().map(|p| (p[0] - c[0]).hypot(p[1] - c[1])).fold(0.0, f64::max);
    assert!((far - 0.2125).abs() < 0.03, "the furthest cut is {far:.3} from the middle: {:?}", &cut[..cut.len().min(6)]);
}

/// Where a ring along the outline meets one round an island, the corner is sharp, as exact
/// offsets make it: the person's islands job, a 90 by 70 pocket with a round
/// island of radius 10 at (40, 50), the ring 12.6 in meets the island's at (37, 27.6).
#[test]
fn a_ring_meets_an_islands_ring_at_a_sharp_corner() {
    let outer = Path::closed(rect([60.0, 50.0], 90.0, 70.0, 0.0));
    let island = Path::closed(circle([40.0, 50.0], 10.0));
    let o = pocket_of(vec![outer, island], 6.0, 0.4);
    let moves = generate(&o, M, &SHEET, None).unwrap();
    let near = moves.iter().filter(|m| !m.rapid).map(|m| (m.p[0] - 37.0).hypot(m.p[1] - 27.6)).fold(f64::MAX, f64::min);
    assert!(near < 0.05, "the corner is cut {near} short");
}

/// A wide stepover leaves the corners between rings: each ring after the first reaches into
/// its corners, out to where the ring before stopped clearing, as the saved slot pockets do
/// (a 94% stepover with a 3.175 mm tool: ears 1.96 mm long, their tips 3.18 from the walls).
#[test]
fn a_wide_stepover_reaches_into_the_corners() {
    let mut o = pocket_of(vec![Path::closed(rect([50.0, 50.0], 40.0, 20.0, 0.0))], 3.175, 0.94);
    o.cut_depth = 1.0;
    let moves = generate(&o, M, &SHEET, None).unwrap();
    let r = 3.175 / 2.0;
    let step = 3.175 * 0.94;
    // The corner of the second ring, and where its ear ends: 3.18 in from both walls.
    let tip = [30.0 + 2.0 * r, 40.0 + 2.0 * r];
    let near = moves.iter().filter(|m| !m.rapid).map(|m| (m.p[0] - tip[0]).hypot(m.p[1] - tip[1])).fold(f64::MAX, f64::min);
    assert!(near < 0.02, "the ear ends {near} from where it should");
    let corner = [30.0 + r + step, 40.0 + r + step];
    assert!(moves.iter().any(|m| !m.rapid && (m.p[0] - corner[0]).hypot(m.p[1] - corner[1]) < 0.02));
}

/// A little step in a ring's side, which goes on straight either side of it, gets no ear.
#[test]
fn a_step_in_a_straight_side_gets_no_ear() {
    let mut ring = vec![[0.0, 0.0], [20.0, 0.0], [20.0, 0.3], [40.0, 0.3], [40.0, 10.0], [0.0, 10.0]];
    let mut pieces = Vec::new();
    let out = with_corner_ears(std::mem::take(&mut ring), 0.4, &[], &mut pieces, 1.6, 0.05);
    // The four corners of the box get ears (two points each); the step's two corners none.
    assert_eq!(out.len(), 6 + 4 * 2, "{out:?}");
}

/// Where a pocket is exactly twice a ring's level wide, that ring has no width and isn't cut:
/// the person's islands job, two bars 30 high joined by a 7 wide neck, cut with a 6 mm tool at
/// 40%: the ring 15 in is only the bump at the neck, not the whole middle of each bar.
#[test]
fn a_ring_with_no_width_is_not_cut() {
    let shape = vec![
        [120.0, 15.0],
        [185.0, 15.0],
        [185.0, 45.0],
        [156.0, 45.0],
        [156.0, 55.0],
        [185.0, 55.0],
        [185.0, 85.0],
        [120.0, 85.0],
        [120.0, 55.0],
        [149.0, 55.0],
        [149.0, 45.0],
        [120.0, 45.0],
    ];
    let o = pocket_of(vec![Path::closed(shape)], 6.0, 0.4);
    let moves = generate(&o, M, &SHEET, None).unwrap();
    let along_middle = moves.windows(2).filter(|w| !w[1].rapid).filter(|w| {
        let mid = [(w[0].p[0] + w[1].p[0]) / 2.0, (w[0].p[1] + w[1].p[1]) / 2.0];
        (w[0].p[1] - w[1].p[1]).abs() < 0.01
            && ((mid[1] - 30.0).abs() < 0.05 || (mid[1] - 70.0).abs() < 0.05)
            && (mid[0] < 145.0 || mid[0] > 160.0)
    });
    let found: Vec<_> = along_middle.map(|w| (w[0].p, w[1].p)).collect();
    assert!(found.is_empty(), "nothing along the bars' middle lines away from the neck: {found:?}");
    // The bump at the neck is still cut.
    assert!(moves.iter().any(|m| !m.rapid && (m.p[1] - 30.4).abs() < 0.1 && (m.p[0] - 152.5).abs() < 0.5));
}

/// A ring pocket starts on the side where its shape starts, as the saved jobs do: the innermost
/// ring at its point nearest the shape's start carried in ring by ring, and the rings around it
/// from where the tool comes out, so the plunge moves with the shape's first point.
#[test]
fn a_ring_pocket_starts_on_the_side_of_the_shape_start() {
    let first_cut = |pts: Vec<P>| {
        let o = pocket_of(vec![Path::closed(pts)], 3.0, 0.4);
        let moves = generate(&o, M, &SHEET, None).unwrap();
        let c = cuts(&moves);
        c[0]
    };
    // From the bottom right corner, then the same rectangle from its top left.
    let a = first_cut(vec![[40.0, 0.0], [40.0, 20.0], [0.0, 20.0], [0.0, 0.0]]);
    let b = first_cut(vec![[0.0, 20.0], [0.0, 0.0], [40.0, 0.0], [40.0, 20.0]]);
    assert!(a[0] > 20.0 && a[1] <= 10.0 + 1e-6, "{a:?}");
    assert!(b[0] < 20.0 && b[1] >= 10.0 - 1e-6, "{b:?}");
}

#[test]
fn a_pocket_stays_down_from_ring_to_ring_and_within_its_walls() {
    let mut o = pocket_of(vec![Path::closed(rect([50.0, 50.0], 60.0, 40.0, 0.0))], 3.175, 0.4);
    o.cut_depth = 2.0;
    o.tool.pass_depth = 1.0;
    // One way down for each of the two depths, not one for each ring; staying down from one
    // depth to the next, only the first comes from above.
    o.fewer_lifts = false;
    let lifting = generate(&o, M, &SHEET, None).unwrap();
    assert_eq!(lifting.windows(2).filter(|w| w[0].rapid && !w[1].rapid).count(), 2);
    o.fewer_lifts = true;
    let moves = generate(&o, M, &SHEET, None).unwrap();
    let plunges = moves.windows(2).filter(|w| w[0].rapid && !w[1].rapid).count();
    assert_eq!(plunges, 1);
    for m in moves.iter().filter(|m| !m.rapid) {
        let d = distance_to_path([m.p[0], m.p[1]], &o.paths[0]);
        assert!(d >= 3.175 / 2.0 - 0.03, "into the wall at {:?}: {d}", m.p);
    }
    assert!(left_in(&o, &moves).is_empty());
}

#[test]
fn a_pocket_lifts_rather_than_cross_an_island() {
    // Two lobes joined by a neck narrower than the tool: nothing can pass between them.
    let shape = vec![
        [0.0, 0.0],
        [40.0, 0.0],
        [40.0, 18.5],
        [60.0, 18.5],
        [60.0, 0.0],
        [100.0, 0.0],
        [100.0, 40.0],
        [60.0, 40.0],
        [60.0, 21.5],
        [40.0, 21.5],
        [40.0, 40.0],
        [0.0, 40.0],
    ];
    let o = pocket_of(vec![Path::closed(shape)], 6.0, 0.4);
    let moves = generate(&o, M, &SHEET, None).unwrap();
    for w in moves.windows(2).filter(|w| !w[1].rapid) {
        let mid = [(w[0].p[0] + w[1].p[0]) / 2.0, (w[0].p[1] + w[1].p[1]) / 2.0];
        assert!(distance_to_path(mid, &o.paths[0]) >= 3.0 - 0.05, "cutting into the neck at {mid:?}");
    }
}

#[test]
fn squared_distances_are_exact() {
    let (nx, ny) = (7, 5);
    let mut marked = vec![false; nx * ny];
    marked[2 * nx + 3] = true;
    let d = squared_distances(&marked, nx, ny);
    assert_eq!(d[2 * nx + 3], 0.0);
    assert_eq!(d[2 * nx + 6], 9.0);
    assert_eq!(d[4 * nx], 13.0);
}
