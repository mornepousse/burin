//! Tests of the height grids and the carve simulation.

use super::*;
use crate::geometry::geom::{circle, rect, Path};

fn comp(profile: Profile, combine: Combine, r: f64) -> Component {
    Component {
        surface: None,
        name: "c".into(),
        paths: vec![Path::closed(circle([5.0, 5.0], r))],
        profile,
        height: 0.5,
        base: 0.0,
        combine,
        visible: true,
        whole: false,
        ..Default::default()
    }
}

#[test]
fn dome_peaks_in_the_middle_and_is_zero_outside() {
    let g = compose(&[comp(Profile::Round, Combine::Add, 2.0)], 10.0, 10.0, 40_000).unwrap();
    assert!((g.sample(5.0, 5.0) - 0.5).abs() < 0.02);
    assert_eq!(g.sample(0.5, 0.5), 0.0);
    let mid = g.sample(6.0, 5.0);
    assert!(mid > 0.3 && mid < 0.5, "shoulder of the dome is {mid}");
}

#[test]
fn subtract_lowers_and_merge_keeps_the_higher() {
    let base = Component { paths: vec![Path::closed(rect([5.0, 5.0], 8.0, 8.0, 0.0))], ..comp(Profile::Flat, Combine::Add, 1.0) };
    let cut = Component { height: 0.2, ..comp(Profile::Flat, Combine::Subtract, 1.0) };
    let g = compose(&[base.clone(), cut], 10.0, 10.0, 40_000).unwrap();
    assert!((g.sample(5.0, 5.0) - 0.3).abs() < 1e-3);
    assert!((g.sample(2.0, 2.0) - 0.5).abs() < 1e-3);
    let tall = Component { height: 0.9, ..comp(Profile::Flat, Combine::Merge, 1.0) };
    let g = compose(&[base, tall], 10.0, 10.0, 40_000).unwrap();
    assert!((g.sample(5.0, 5.0) - 0.9).abs() < 1e-3);
}

#[test]
fn a_dish_goes_below_zero_only_into_something() {
    let dish = Component { height: 0.3, ..comp(Profile::Round, Combine::Subtract, 2.0) };
    let alone = compose(std::slice::from_ref(&dish), 10.0, 10.0, 40_000).unwrap();
    assert_eq!(alone.sample(5.0, 5.0), 0.0, "with nothing under it, nothing is cut");
    let plane = Component {
        name: "Zero Plane".into(),
        paths: vec![Path::closed(rect([5.0, 5.0], 10.0, 10.0, 0.0))],
        height: 0.0,
        whole: true,
        ..comp(Profile::Flat, Combine::Add, 1.0)
    };
    let g = compose(&[plane, dish], 10.0, 10.0, 40_000).unwrap();
    assert!((g.sample(5.0, 5.0) + 0.3).abs() < 1e-2, "the dish's bottom is at -0.3: {}", g.sample(5.0, 5.0));
    assert_eq!(g.sample(1.0, 1.0), 0.0);
    assert_eq!(g.max(), 0.0);
    // Cutting deeper than a raised shape goes on through it too.
    let base =
        Component { paths: vec![Path::closed(rect([5.0, 5.0], 8.0, 8.0, 0.0))], height: 0.1, ..comp(Profile::Flat, Combine::Add, 1.0) };
    let deep = Component { height: 0.4, ..comp(Profile::Flat, Combine::Subtract, 1.0) };
    let g = compose(&[base, deep], 10.0, 10.0, 40_000).unwrap();
    assert!((g.sample(5.0, 5.0) + 0.3).abs() < 1e-3);
}

/// Follows a closed loop with an end mill.
fn cut_loop(sim: &mut Sim, dia: f64, pts: &[[f64; 2]], z: f64) {
    let cutter = Cutter::new(ToolKind::EndMill, dia, 0.0, sim.grid.cell);
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        sim.cut_move(&cutter, &mut [], [a[0], a[1], z], [b[0], b[1], z], 0);
    }
}

#[test]
fn a_cut_ring_frees_the_middle_and_only_that_piece_is_removed() {
    let mut sim = Sim::new(10.0, 10.0, 0.5, 250_000);
    cut_loop(&mut sim, 0.25, &circle([5.0, 5.0], 2.0), -0.5);
    assert!(sim.is_through((7.0 / sim.grid.cell).round() as usize, (5.0 / sim.grid.cell).round() as usize));
    assert!(sim.remove_waste(5.0, 5.0), "the disc is loose");
    assert!(sim.grid.sample(5.0, 5.0) <= -0.49);
    assert_eq!(sim.grid.sample(1.0, 1.0), 0.0, "the outside stays");
    assert!(!sim.remove_waste(1.0, 1.0), "the last piece cannot be removed");
}

/// Going out from a point, how far until the surface comes up through `level`.
fn crossing(g: &Grid, c: [f64; 2], angle: f64, from: f64, to: f64, level: f32) -> f64 {
    let at = |r: f64| g.sample(c[0] + r * angle.cos(), c[1] + r * angle.sin());
    let (mut lo, mut hi) = (from, to);
    for _ in 0..40 {
        let mid = (lo + hi) / 2.0;
        if at(mid) < level {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

/// How far a round edge strays from a true circle, measured all the way around.
fn roundness(g: &Grid, c: [f64; 2], from: f64, to: f64, level: f32) -> (f64, f64) {
    let radii: Vec<f64> = (0..720).map(|i| crossing(g, c, i as f64 / 720.0 * std::f64::consts::TAU, from, to, level)).collect();
    let (low, high) = radii.iter().fold((f64::MAX, f64::MIN), |(l, h), r| (l.min(*r), h.max(*r)));
    ((low + high) / 2.0, high - low)
}

#[test]
fn a_round_cut_has_no_stair_steps() {
    let mut sim = Sim::new(10.0, 10.0, 0.5, 1_000_000);
    // A small tool following a many-sided circle: the wall sits at radius 2.125.
    let pts: Vec<[f64; 2]> = (0..2880)
        .map(|i| {
            let a = i as f64 / 2880.0 * std::f64::consts::TAU;
            [5.03 + 2.0 * a.cos(), 5.017 + 2.0 * a.sin()]
        })
        .collect();
    cut_loop(&mut sim, 0.25, &pts, -0.5);
    let (radius, spread) = roundness(&sim.grid, [5.03, 5.017], 2.0, 2.3, -0.25);
    assert!((radius - 2.125).abs() < 0.005, "radius {radius}");
    // Whole cells would make this at least one cell (0.01); it must be a small part of one.
    assert!(spread < sim.grid.cell * 0.25, "the edge wanders by {spread}, the cell is {}", sim.grid.cell);
}

#[test]
fn a_cut_lands_between_the_cells_where_the_tool_really_is() {
    let edge_for = |y: f64| {
        let mut sim = Sim::new(10.0, 10.0, 0.5, 1_000_000);
        let c = Cutter::new(ToolKind::EndMill, 0.25, 0.0, sim.grid.cell);
        sim.cut_move(&c, &mut [], [1.0, y, -0.2], [9.0, y, -0.2], 0);
        crossing(&sim.grid, [5.0, y], std::f64::consts::FRAC_PI_2, 0.0, 0.3, -0.1) + y
    };
    // Moves of a third of a cell show up as moves of the wall.
    let cell = Sim::new(10.0, 10.0, 0.5, 1_000_000).grid.cell;
    let (a, b) = (edge_for(5.0), edge_for(5.0 + cell / 3.0));
    assert!(((b - a) - cell / 3.0).abs() < cell * 0.1, "{a} {b} cell {cell}");
    assert!((a - 5.125).abs() < cell * 0.1, "{a}");
}

#[test]
fn many_tiny_moves_cut_the_same_as_one_long_one() {
    let mut one = Sim::new(10.0, 10.0, 0.5, 250_000);
    let c = Cutter::new(ToolKind::BallNose, 0.25, 0.0, one.grid.cell);
    one.cut_move(&c, &mut [], [2.0, 5.0, -0.1], [8.0, 5.0, -0.1], 0);
    let mut tiny = Sim::new(10.0, 10.0, 0.5, 250_000);
    let n = 3000;
    for i in 0..n {
        let x = |k: usize| 2.0 + 6.0 * k as f64 / n as f64;
        tiny.cut_move(&c, &mut [], [x(i), 5.0, -0.1], [x(i + 1), 5.0, -0.1], 0);
    }
    let worst = one.grid.data.iter().zip(&tiny.grid.data).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    // Only the very end of the path may stop a fraction of a cell short.
    let mid = (0..one.grid.ny).map(|y| y * one.grid.nx + (5.0 / one.grid.cell) as usize);
    let worst_mid = mid.map(|i| (one.grid.data[i] - tiny.grid.data[i]).abs()).fold(0.0, f32::max);
    assert!(worst_mid < 0.002, "{worst_mid}");
    assert!(worst < 0.05, "{worst}");
}

#[test]
fn cutting_the_same_path_again_changes_nothing() {
    let mut sim = Sim::new(10.0, 10.0, 0.5, 250_000);
    cut_loop(&mut sim, 0.25, &circle([5.0, 5.0], 2.0), -0.2);
    let once = sim.grid.data.clone();
    cut_loop(&mut sim, 0.25, &circle([5.0, 5.0], 2.0), -0.2);
    assert_eq!(once, sim.grid.data);
}

#[test]
fn a_v_bit_leaves_its_true_slope_and_a_thin_tool_reaches_its_depth() {
    let mut sim = Sim::new(10.0, 10.0, 0.5, 1_000_000);
    // A 90 degree bit: the surface rises as much as it moves sideways.
    let c = Cutter::new(ToolKind::VBit, 1.0, 90.0, sim.grid.cell);
    sim.cut_move(&c, &mut [], [1.0, 5.0, -0.2], [9.0, 5.0, -0.2], 0);
    for (off, want) in [(0.0, -0.2), (0.05, -0.15), (0.1, -0.1), (0.15, -0.05), (0.3, 0.0)] {
        let got = sim.grid.sample(5.0, 5.0 + off) as f64;
        assert!((got - want).abs() < 0.012, "{off}: {got} vs {want}");
    }
    let mut sim = Sim::new(10.0, 10.0, 0.5, 1_000_000);
    let thin = Cutter::new(ToolKind::Engraving, 0.005, 30.0, sim.grid.cell);
    sim.cut_move(&thin, &mut [], [1.0, 5.003, -0.1], [9.0, 5.003, -0.1], 0);
    let lowest = (450..550).map(|i| sim.grid.sample(5.0, i as f64 * 0.01)).fold(0.0, f32::min);
    assert!(lowest < -0.05, "{lowest}");
}

#[test]
fn a_cut_never_goes_below_the_material_and_tags_what_it_touched() {
    let mut sim = Sim::new(10.0, 10.0, 0.5, 40_000);
    let mut tags = vec![255u8; sim.grid.data.len()];
    let c = Cutter::new(ToolKind::EndMill, 0.5, 0.0, sim.grid.cell);
    sim.cut_move(&c, &mut tags, [5.0, 5.0, -3.0], [6.0, 5.0, -3.0], 7);
    assert!(sim.grid.data.iter().all(|v| *v >= -0.5));
    let i = (5.5 / sim.grid.cell).round() as usize;
    let j = (5.0 / sim.grid.cell).round() as usize;
    assert_eq!(tags[j * sim.grid.nx + i], 7);
    assert_eq!(tags[0], 255);
}

#[test]
fn a_flat_shape_has_a_smooth_edge_too() {
    let comp = Component {
        name: "disc".into(),
        paths: vec![Path::closed(circle([5.03, 5.017], 2.0))],
        profile: Profile::Flat,
        height: 0.5,
        base: 0.0,
        combine: Combine::Add,
        visible: true,
        surface: None,
        whole: false,
        ..Default::default()
    };
    let g = component_height(&comp, 10.0, 10.0, 1_000_000);
    // Turned upside down, so going outward climbs through the level as with a hole.
    let flipped = Grid { data: g.data.iter().map(|v| -v).collect(), ..g.clone() };
    let (radius, spread) = roundness(&flipped, [5.03, 5.017], 1.8, 2.2, -0.25);
    // The outline itself has 128 sides, so it strays by about 2r(1 - cos(pi/128)).
    assert!((radius - 2.0).abs() < 0.005, "radius {radius}");
    assert!(spread < 0.0012 + g.cell * 0.2, "the edge wanders by {spread}, the cell is {}", g.cell);
}

#[test]
fn ball_tool_surface_never_gouges() {
    let g = compose(&[comp(Profile::Round, Combine::Add, 2.0)], 10.0, 10.0, 40_000).unwrap();
    let t = tool_surface(&g, ToolKind::BallNose, 0.5, 0.0);
    for (a, b) in t.data.iter().zip(&g.data) {
        assert!(a >= b, "tool tip must stay on or above the surface");
    }
}
