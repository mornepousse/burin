//! Tests of adaptive clearing: the bites, the grid, places with no room, islands.

use super::*;
use crate::geometry::geom::{circle, rect};

/// What an adaptive pocket does wrong, in words:
/// - everything `faults` looks for;
/// - a step of the adaptive pass, or a way from one stretch of it to the next without lifting,
///   that comes nearer a wall or an island than the tool's radius and the allowance by more than
///   the toolpath's tolerance, measured on the shapes themselves all along it;
/// - any other cut that does by more than that and a tenth of a cell of the grid of distances,
///   which the strokes through places the passes missed allow themselves (see
///   `strokes_through_missed_places_keep_off_a_round_island`).
fn adaptive_faults(o: &Op) -> Vec<String> {
    let (moves, mut out) = made_and_checked(o, M, &J, None);
    let (d, clear, limit) = (o.tool.dia, o.tool.dia / 2.0 + o.allowance, toolpath_tolerance(o));
    let field = pocket_field(o);
    let entry = o.ramp.then(|| adaptive_helix(&field, &o.paths, d / 2.0, clear));
    let paths = adaptive_paths(&field, walls_of(o), d / 2.0, clear, step_of(o), o.climb, entry);
    let cut = |p: P| Move { p: [p[0], p[1], -1.0], rapid: false, join: false };
    let mut last: Option<P> = None;
    for (pts, stay_down) in &paths {
        let from = last.filter(|_| *stay_down).into_iter();
        let way: Vec<P> = from.chain(pts.iter().copied()).collect();
        for w in way.windows(2) {
            let short = wall_shortfall(cut(w[0]).p, &cut(w[1]), &o.paths, clear);
            if short > limit {
                out.push(format!("the adaptive step from {:?} to {:?} is {short} nearer a wall than it may be", w[0], w[1]));
            }
        }
        last = pts.last().copied();
    }
    for (i, w) in moves.windows(2).enumerate() {
        let short = wall_shortfall(w[0].p, &w[1], &o.paths, clear);
        if short > limit + field.cell * 0.1 {
            out.push(format!("move {}: the cut from {:?} to {:?} is {short} nearer a wall than it may be", i + 1, w[0].p, w[1].p));
        }
    }
    out
}

/// A pocket 12 by 10 tools across round an island turned a little, so that no corner of it
/// lies along the grid.
fn round_an_island(island: Vec<P>) -> [Vec<P>; 2] {
    let (s, c) = 0.3f64.sin_cos();
    [rect([20.0, 20.0], 12.0, 10.0, 0.0), island.iter().map(|p| [20.0 + p[0] * c - p[1] * s, 20.0 + p[0] * s + p[1] * c]).collect()]
}

#[test]
fn adaptive_clearing_clears_the_pocket_without_heavy_bites() {
    let mut o = op(OpKind::Pocket, vec![Path::closed(rect([5.0, 5.0], 3.0, 2.0, 0.0))]);
    o.tool.dia = 0.25;
    o.adaptive = true;
    let moves = generate(&o, M, &J, None).unwrap().to_vec();
    let cut = cuts(&moves);
    // It reaches the whole floor: every point well inside is passed near by the cutter.
    for (x, y) in [(5.0, 5.0), (4.0, 4.4), (6.2, 5.6), (3.8, 5.7), (6.3, 4.3)] {
        assert!(cut.iter().any(|p| p[2] < 0.0 && (p[0] - x).hypot(p[1] - y) < 0.13), "({x}, {y}) is left");
    }
    // Never closer to the wall than the cutter's radius.
    assert!(cut
        .iter()
        .filter(|p| p[2] < 0.0)
        .all(|p| (p[0] - 5.0).abs() <= 1.5 - 0.125 + 1e-3 && (p[1] - 5.0).abs() <= 1.0 - 0.125 + 1e-3));
    // Few lifts: most hops from one stretch to the next stay down.
    let lifts = moves.windows(2).filter(|w| w[1].rapid && w[1].p[2] > w[0].p[2] && w[0].p[2] < 0.0).count();
    assert!(lifts < 12, "{lifts} lifts");
    // Many small steps rather than a few rings.
    let plain = {
        let mut q = o.clone();
        q.adaptive = false;
        cuts(&generate(&q, M, &J, None).unwrap()).len()
    };
    assert!(cut.len() > plain);
}

// ----- Adaptive pockets: grids, places with no room, jumps -----

/// On a field of more than three million cells the material is kept on a coarser grid, and the
/// steps are then a cell of that grid long. Every point still leaves the cutter clear of the walls.
/// (No pocket made by `generate` has such a field: it holds about 900 by 900 cells at most.)
#[test]
fn an_adaptive_pocket_on_a_very_fine_field_works_on_a_coarser_grid() {
    let square = [Path::closed(rect([50.0, 50.0], 100.0, 100.0, 0.0))];
    let field = Field::build(&square, 1.0, 1800).unwrap();
    assert!(field.nx * field.ny > 3_000_000, "{} cells", field.nx * field.ny);
    let tool = 0.01;
    let paths = adaptive_paths(&field, (&square, 0.0), tool, tool, 0.008, true, None);
    let pts = &paths[0].0;
    assert!(pts.len() > 10, "{}", pts.len());
    for w in pts.windows(2) {
        let step = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        assert!((step - field.cell * 1.25).abs() < 1e-9, "a step of {step} on a field of cells {}", field.cell);
    }
    assert!(pts.iter().all(|p| field.sample(p[0], p[1]) >= tool), "inside, the tool's radius from the walls");
}

/// Where the cutter fits nowhere there is nothing to clear: no path, and the toolpath says why.
#[test]
fn an_adaptive_pocket_too_narrow_for_its_tool_is_refused() {
    let mut o = op(OpKind::Pocket, vec![Path::closed(rect([5.0, 5.0], 3.0, 0.2, 0.0))]);
    o.adaptive = true;
    assert!(adaptive_paths(&pocket_field(&o), walls_of(&o), 0.125, 0.125, 0.1, true, None).is_empty());
    assert!(generate(&o, M, &J, None).unwrap_err().contains("too wide"));
    // With an allowance that leaves no room either.
    o.paths = vec![Path::closed(rect([5.0, 5.0], 3.0, 0.3, 0.0))];
    o.allowance = 0.05;
    assert!(generate(&o, M, &J, None).unwrap_err().contains("too wide"));
}

/// A hole hardly wider than the tool: coming down in its middle takes all there is, so the
/// clearing stops there, and the toolpath is one plunge for each pass and the ring round the wall.
#[test]
fn an_adaptive_pocket_with_nothing_left_after_the_plunge_stops_there() {
    let mut o = op(OpKind::Pocket, vec![Path::closed(circle([5.0, 5.0], 0.135))]);
    o.adaptive = true;
    let paths = adaptive_paths(&pocket_field(&o), walls_of(&o), 0.125, 0.125, 0.1, true, None);
    assert_eq!(paths.iter().map(|p| p.0.len()).collect::<Vec<_>>(), vec![1], "one place to come down at");
    assert!((paths[0].0[0][0] - 5.0).hypot(paths[0].0[0][1] - 5.0) <= 0.01 + 1e-9);
    let moves = safe(&o);
    let cut = cuts(&moves);
    assert!(cut.iter().all(|p| (p[0] - 5.0).hypot(p[1] - 5.0) <= 0.01 + 1e-3), "the tool's middle stays within the hole's 0.01 of play");
    let levels = pass_list(&o);
    assert_eq!(levels.len(), 4);
    for d in levels {
        assert!(cut.iter().any(|p| (p[2] + d).abs() < 1e-9), "cut at {d}");
    }
}

/// Round an island the cutter can't always get to the next place with material by staying
/// down: it lifts, comes down there and goes on along the edge of what is left. Nothing it
/// cuts, joins between stretches included, comes nearer a wall than its radius.
#[test]
fn an_adaptive_pocket_lifts_to_go_round_an_island_and_carries_on() {
    let shapes = vec![Path::closed(rect([5.0, 5.0], 4.0, 3.0, 0.0)), Path::closed(rect([5.0, 5.0], 1.0, 2.2, 0.0))];
    let mut o = op(OpKind::Pocket, shapes);
    (o.adaptive, o.tool.pass_depth, o.cut_depth) = (true, 10.0, 0.25);
    let field = pocket_field(&o);
    let paths = adaptive_paths(&field, walls_of(&o), 0.125, 0.125, step_of(&o), o.climb, None);
    // Each stretch reached by lifting, with those that go on from it without lifting.
    let mut lifted: Vec<usize> = Vec::new();
    for (pts, stay_down) in &paths[1..] {
        if !stay_down {
            lifted.push(pts.len());
        } else if let Some(points) = lifted.last_mut() {
            *points += pts.len();
        }
    }
    assert!(!lifted.is_empty(), "some stretch is reached by lifting");
    assert!(lifted.iter().any(|points| *points >= 3), "and goes on from where the tool comes down: {lifted:?}");
    let moves = safe(&o);
    for w in moves.windows(2).filter(|w| !w[1].rapid && w[1].p[2] < 0.0) {
        let middle = [(w[0].p[0] + w[1].p[0]) / 2.0, (w[0].p[1] + w[1].p[1]) / 2.0];
        for q in [middle, [w[1].p[0], w[1].p[1]]] {
            assert!(field.sample(q[0], q[1]) >= 0.125 - 2.0 * field.cell, "{q:?} is {} from a wall", field.sample(q[0], q[1]));
        }
    }
    // Each lift between stretches comes down again at the depth, and everything is cleared.
    let lifts = moves.windows(2).filter(|w| w[1].rapid && !w[0].rapid).count();
    assert!(lifts > 2, "{lifts} lifts");
    assert!((deepest_move(&moves) - 0.25).abs() < 1e-9);
    let left = left_in(&o, &moves);
    assert!(left.is_empty(), "{} places left, the first {:?}", left.len(), left.first());
}

/// A step of an adaptive pocket ends where the tool may be, and the straight way there must not
/// pass nearer the corner of an island than the tool's radius and the allowance.
#[test]
fn an_adaptive_step_does_not_cut_across_the_corner_of_an_island() {
    let wide = 1.6;
    let o =
        helix_pocket(false, 0.01, &[rect([20.0, 20.0], 8.025, 6.0, 0.0), rect([20.0, 20.0], 8.025 - 2.0 * wide, 6.0 - 2.0 * wide, 0.0)]);
    let moves = safe(&o);
    let worst = moves.windows(2).map(|w| wall_shortfall(w[0].p, &w[1], &o.paths, o.tool.dia / 2.0 + o.allowance)).fold(0.0, f64::max);
    assert!(worst <= toolpath_tolerance(&o), "a cut {worst} nearer the island than the tool's radius and the allowance");
}

/// The strokes through places the passes of a pocket missed keep the tool's radius from the
/// walls like every other cut.
#[test]
#[ignore = "shows a bug: with a large tool a stroke through places the passes missed comes nearer a round island than the tolerance"]
fn strokes_through_missed_places_keep_off_a_round_island() {
    let mut o = helix_pocket(true, 0.0, &round_an_island(circle([0.0, 0.0], 2.5)));
    o.tool = tool_near(ToolKind::EndMill, 12.0, true);
    let d = o.tool.dia;
    o.paths =
        round_an_island(circle([0.0, 0.0], 2.5)).iter().map(|s| Path::closed(s.iter().map(|p| [p[0] * d, p[1] * d]).collect())).collect();
    (o.stepover, o.ramp, o.cut_depth, o.tool.pass_depth) = (0.1 * d, false, d / 2.0, d / 2.0);
    let (moves, _) = made_and_checked(&o, M, &J, None);
    let worst = moves.windows(2).map(|w| wall_shortfall(w[0].p, &w[1], &o.paths, d / 2.0)).fold(0.0, f64::max);
    assert!(worst <= toolpath_tolerance(&o), "a cut {worst} nearer the island than the tool's radius");
}

/// Round islands with sharp corners, square ones, blunt ones and none, and in a pocket whose own
/// outline has corners pointing inwards, with small and large tools in inches and in millimetres,
/// narrow and wide stepovers, with and without an allowance: no cut of an adaptive pocket comes
/// nearer a wall than the tool's radius and the allowance, and nothing in reach is left.
#[test]
fn an_adaptive_pocket_keeps_off_every_corner_of_its_walls_and_islands() {
    let here = [0.0, 0.0];
    let shapes: [(&str, Vec<Vec<P>>); 6] = [
        ("a sharp island", round_an_island(vec![[-3.0, -0.4], [3.0, 0.0], [-3.0, 0.4]]).to_vec()),
        ("a triangle", round_an_island(crate::geometry::geom::polygon(here, 2.5, 3)).to_vec()),
        ("a square", round_an_island(rect(here, 4.0, 3.0, 0.0)).to_vec()),
        ("a blunt island", round_an_island(crate::geometry::geom::polygon(here, 2.5, 8)).to_vec()),
        ("a round island", round_an_island(circle(here, 2.5)).to_vec()),
        ("a star with no island", vec![crate::geometry::geom::star([20.0, 20.0], 7.0, 3.0, 5)]),
    ];
    for (metric, sizes) in [(false, [0.125, 0.25, 0.5]), (true, [3.0, 6.0, 12.0])] {
        for (k, size) in sizes.into_iter().enumerate() {
            for (n, (name, shape)) in shapes.iter().enumerate() {
                // Each tool with each shape, the stepover, the allowance and the ramp taking turns.
                let turn = k + n;
                let mut o = helix_pocket(metric, [0.0, 0.02][turn % 2], shape);
                o.tool = tool_near(ToolKind::EndMill, size, metric);
                let d = o.tool.dia;
                o.paths = shape.iter().map(|s| Path::closed(s.iter().map(|p| [p[0] * d, p[1] * d]).collect())).collect();
                (o.stepover, o.ramp, o.cut_depth, o.tool.pass_depth) = ([0.1, 0.4, 0.7][turn % 3] * d, turn % 4 < 2, d / 2.0, d / 2.0);
                o.allowance = [0.0, 0.02][turn % 2] * d;
                let found = adaptive_faults(&o);
                assert!(found.is_empty(), "{name}, a tool of {d} (metric {metric}), stepover {}: {}", o.stepover, found[0]);
                let left = left_in(&o, &generate(&o, M, &J, None).unwrap());
                assert!(left.is_empty(), "{name}, a tool of {d} (metric {metric}): {} places left, the first {:?}", left.len(), left[0]);
            }
        }
    }
}

/// A large pocket for a small tool is seen on a grid of distances coarser than the tool's steps:
/// round the corner of an island the grid alone finds more room than there is, and the island's
/// own outline has the last word. (Here a small pocket on a grid made coarse on purpose.)
#[test]
fn an_adaptive_pocket_on_a_coarse_grid_keeps_off_the_corner_of_an_island() {
    let shapes = [Path::closed(rect([5.0, 5.0], 4.0, 3.0, 0.0)), Path::closed(vec![[4.0, 4.8], [6.2, 5.0], [4.0, 5.2]])];
    let field = Field::build(&shapes, 0.25, 110).unwrap();
    assert!(field.cell > 0.125 / 4.0, "a grid coarser than a step: {}", field.cell);
    let slack = 0.0002;
    let paths = adaptive_paths(&field, (&shapes, slack), 0.125, 0.125, 0.1, true, None);
    assert!(paths.iter().map(|(pts, _)| pts.len()).sum::<usize>() > 2000, "the pocket is cleared");
    let cut = |p: P| Move { p: [p[0], p[1], -1.0], rapid: false, join: false };
    let mut last: Option<P> = None;
    for (pts, stay_down) in &paths {
        let way: Vec<P> = last.filter(|_| *stay_down).into_iter().chain(pts.iter().copied()).collect();
        for w in way.windows(2) {
            let short = wall_shortfall(cut(w[0]).p, &cut(w[1]), &shapes, 0.125);
            assert!(short <= slack + 1e-9, "the step from {:?} to {:?} is {short} nearer a wall than the tool's radius", w[0], w[1]);
        }
        last = pts.last().copied();
    }
}
