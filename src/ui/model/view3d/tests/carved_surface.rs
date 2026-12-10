//! Tests of the walls, floors and slopes a tool leaves, as the 3D view shows them.

use super::*;

#[test]
fn a_round_hole_has_a_smooth_edge_on_screen() {
    // Cut as the simulation does, then seen from straight above at a high zoom.
    let mut sim = crate::model3d::relief::Sim::new(10.0, 10.0, 0.5, 1_000_000);
    let cutter = crate::model3d::relief::Cutter::new(crate::model3d::relief::ToolKind::EndMill, 0.25, 0.0, sim.grid.cell);
    let pts: Vec<[f64; 2]> = (0..=1440)
        .map(|i| {
            let a = i as f64 / 1440.0 * std::f64::consts::TAU;
            [5.0 + 0.5 * a.cos(), 5.0 + 0.5 * a.sin()]
        })
        .collect();
    for w in pts.windows(2) {
        sim.cut_move(&cutter, &mut [], [w[0][0], w[0][1], -0.5], [w[1][0], w[1][1], -0.5], 0);
    }
    let baked = Baked::new(&sim.grid, Some(&sim), 0.0, 0.5, 10.0, 10.0);
    let mut s = scene(&baked);
    let cam = Camera { zoom: 7.0, ..Camera::look(0.0, 0.0) };
    s.proj = Projection::new(cam, TEST_VIEW, 10.0, 10.0);
    let picture = s.render(TEST_VIEW, 700, 700, 1, EDGE_SAMPLES);
    // Across the outer edge, along many directions: where the picture crosses half cover.
    let centre = s.proj.project(5.0, 5.0, 0.0);
    let px_per_unit = s.proj.project(6.0, 5.0, 0.0).x - centre.x;
    let spots: Vec<f32> = (0..360)
        .map(|i| {
            let a = i as f32 / 360.0 * std::f32::consts::TAU;
            let mut last = 0.0;
            for k in 0..200 {
                let r = 0.56 * px_per_unit + k as f32 * 0.25;
                let (x, y) = (centre.x + r * a.cos(), centre.y + r * a.sin());
                let c = picture[y as usize * 700 + x as usize];
                last = r;
                // Past the dark hole and back on the bright top.
                if c.a() > 200 && c.r() > 150 {
                    break;
                }
            }
            last
        })
        .collect();
    // Lighting moves this line gently around the circle; whole cells would make it jump.
    let cell_px = baked.cell * px_per_unit;
    let worst = (0..360).map(|i| (spots[i] - spots[(i + 1) % 360]).abs()).fold(0.0, f32::max);
    assert!(worst < cell_px * 0.8, "the edge jumps by {worst} pixels, a cell is {cell_px}");
}

#[test]
fn walls_are_shaded_without_stripes_around_a_curve() {
    let mut sim = crate::model3d::relief::Sim::new(10.0, 10.0, 0.5, 1_000_000);
    let cutter = crate::model3d::relief::Cutter::new(crate::model3d::relief::ToolKind::EndMill, 0.25, 0.0, sim.grid.cell);
    let pts: Vec<[f64; 2]> = (0..=2880)
        .map(|i| {
            let a = i as f64 / 2880.0 * std::f64::consts::TAU;
            [5.0 + 2.0 * a.cos(), 5.0 + 2.0 * a.sin()]
        })
        .collect();
    for w in pts.windows(2) {
        sim.cut_move(&cutter, &mut [], [w[0][0], w[0][1], -0.5], [w[1][0], w[1][1], -0.5], 0);
    }
    let baked = Baked::new(&sim.grid, Some(&sim), 0.0, 0.5, 10.0, 10.0);
    // Halfway down the outer wall, step by small steps around the part facing the light.
    let at = |deg: f64| {
        let a = deg.to_radians();
        let (x, y) = ((5.0 + 2.125 * a.cos()) as f32, (5.0 + 2.125 * a.sin()) as f32);
        baked.brightness(x, y, -0.25)
    };
    let mut worst = 0f32;
    let mut deg = 20.0;
    while deg < 70.0 {
        worst = worst.max((at(deg) - at(deg + 0.1)).abs());
        deg += 0.1;
    }
    assert!(worst < 0.02, "brightness jumps by {worst} between neighbouring spots");
}

#[test]
fn walls_stand_upright_and_stay_where_the_tool_left_them() {
    let sim = cut_pocket(ToolKind::EndMill, 0.5, 0.0, 0.2);
    let baked = Baked::new(&sim.grid, Some(&sim), 0.0, 0.5, 10.0, 10.0);
    let cell = baked.cell;
    // The tool's edge along the left: it stopped at 3.037, its radius from there, between two cells.
    let wall = 3.037 - 0.25;
    let height = |x: f32| baked.height(x, 5.0);
    // Half a cell either side is already flat, not a slope reaching a cell and more each way.
    assert!(height(wall - 0.5 * cell).abs() < 1e-4, "the top: {}", height(wall - 0.5 * cell));
    assert!((height(wall + 0.5 * cell) + 0.2).abs() < 1e-4, "the floor: {}", height(wall + 0.5 * cell));
    assert!(height(wall - 0.05 * cell) > -0.1 && height(wall + 0.05 * cell) < -0.1, "the wall is at the tool's edge");
    // And the corner between them isn't rounded: at most a third of a cell is on the wall.
    let on_wall = (0..300)
        .filter(|k| {
            let h = height(wall - cell + *k as f32 / 150.0 * cell);
            h < -0.002 && h > -0.198
        })
        .count();
    assert!(on_wall < 50, "{on_wall} of 150 spots a cell");
}

#[test]
fn the_real_slope_of_a_tool_stays_a_slope() {
    // A groove from a 90 degree V-bit, not as deep as its cone: its sides are true slopes, not walls.
    let mut sim = crate::model3d::relief::Sim::new(10.0, 10.0, 0.5, 250_000);
    let cutter = crate::model3d::relief::Cutter::new(ToolKind::VBit, 1.0, 90.0, sim.grid.cell);
    sim.cut_move(&cutter, &mut [], [2.0, 5.03, -0.2], [8.0, 5.03, -0.2], 0);
    assert!(!sim.walls.contains(&crate::model3d::relief::WALL), "nothing here stands for a wall");
    let baked = Baked::new(&sim.grid, Some(&sim), 0.0, 0.5, 10.0, 10.0);
    // Coming down its side the height is exactly the tool's, however finely it is looked at.
    for k in 0..2000 {
        let across = 0.0001 + k as f32 * 0.0000995;
        let h = baked.height(5.0, 5.03 + across);
        assert!((h + 0.2 - across).abs() < 0.0006, "{across}: {h}");
    }
    // And it ends sharply at the top, where the point no longer reaches.
    assert_eq!(baked.height(5.0, 5.03 + 0.201), 0.0);
    assert!((baked.height(5.0, 5.03 + 0.199) + 0.001).abs() < 0.0006);
}

#[test]
fn a_ball_nose_groove_has_the_tools_true_curve() {
    let mut sim = Sim::new(100.0, 100.0, 13.0, 250_000);
    let ball = Cutter::new(ToolKind::BallNose, 8.0, 0.0, sim.grid.cell);
    sim.cut_move(&ball, &mut [], [20.0, 50.03, -2.0], [80.0, 50.03, -2.0], 0);
    let baked = Baked::new(&sim.grid, Some(&sim), 0.0, 13.0, 100.0, 100.0);
    // A circle of radius 4 with its lowest point at -2, in fine steps much smaller than a cell.
    for k in 0..600 {
        let off = k as f32 / 600.0 * 3.4;
        let want = (-2.0 + 4.0 - (16.0 - off * off).sqrt()).min(0.0);
        let h = baked.height(50.0, 50.03 + off);
        assert!((h - want).abs() < 0.01, "{off}: {h}, not {want}");
    }
}

#[test]
fn a_pointed_tool_only_counts_as_far_as_it_reaches() {
    // A wide V-bit barely touching: moves far from a point are not gone through for it.
    let mut sim = Sim::new(100.0, 100.0, 13.0, 250_000);
    let bit = Cutter::new(ToolKind::VBit, 60.0, 90.0, sim.grid.cell);
    for k in 0..50 {
        let y = 10.0 + k as f64 * 1.5;
        sim.cut_move(&bit, &mut [], [20.0, y, -0.2], [80.0, y, -0.2], 0);
    }
    let index = CutIndex::build(&sim).unwrap();
    assert!(index.crowding < 30.0, "{}", index.crowding);
}

#[test]
fn a_surface_too_crowded_with_moves_is_drawn_from_the_grid_and_stays_quick() {
    // A thick raster of a round tool over a small sheet, beside an upright cut.
    let mut sim = Sim::new(20.0, 20.0, 13.0, 250_000);
    let ball = Cutter::new(ToolKind::BallNose, 8.0, 0.0, sim.grid.cell);
    let mill = Cutter::new(ToolKind::EndMill, 2.0, 0.0, sim.grid.cell);
    for k in 0..6000 {
        let t = k as f64 / 6000.0;
        let (x, y) = (2.0 + 16.0 * t, 2.0 + 16.0 * (t * 60.0).sin().abs());
        sim.cut_move(&ball, &mut [], [x, y, -1.0], [x + 0.01, y, -1.0], 0);
    }
    sim.cut_move(&mill, &mut [], [16.03, 3.0, -5.0], [16.03, 18.0, -5.0], 1);
    assert!(sim.walls.contains(&WALL));
    let index = crate::model3d::relief::CutIndex::build(&sim).unwrap();
    assert!(index.crowding > MOST_CROWDING, "{}", index.crowding);
    let baked = Baked::new(&sim.grid, Some(&sim), 0.0, 13.0, 20.0, 20.0);
    assert!(!baked.walls.iter().any(|w| *w), "nothing is looked up");
    // The picture is still right, as far as the grid goes.
    assert!(baked.height(16.03, 12.0) < -4.9);
}

#[test]
fn a_wall_beside_a_light_cut_is_still_exact_when_a_shape_costs_too_much() {
    // Round cuts over much of the sheet, not very crowded, beside a wall.
    let mut sim = Sim::new(100.0, 100.0, 13.0, 250_000);
    let ball = Cutter::new(ToolKind::BallNose, 10.0, 0.0, sim.grid.cell);
    let mill = Cutter::new(ToolKind::EndMill, 3.0, 0.0, sim.grid.cell);
    for row in 0..40 {
        let y = 5.0 + row as f64 * 2.0;
        for k in 0..80 {
            let x = 5.0 + k as f64;
            sim.cut_move(&ball, &mut [], [x, y, -2.0], [x + 1.0, y, -2.0], 0);
        }
    }
    sim.cut_move(&mill, &mut [], [50.03, 92.0, -5.0], [90.03, 92.0, -5.0], 1);
    let baked = Baked::new(&sim.grid, Some(&sim), 0.0, 13.0, 100.0, 100.0);
    let shaped = (0..sim.walls.len()).filter(|i| sim.walls[*i] == crate::model3d::relief::SHAPED);
    assert!(shaped.clone().count() > 1000 && shaped.clone().all(|i| !baked.walls[i]), "these come from the grid");
    assert_eq!(baked.height(70.0, 93.53), 0.0);
    assert!((baked.height(70.0, 93.47) + 5.0).abs() < 1e-3, "{}", baked.height(70.0, 93.47));
}

#[test]
fn a_model_keeps_its_gentle_slopes_exactly() {
    let baked = surface(40_000, |x, _| Some(-0.02 * x as f32));
    let at = baked.height(5.03, 5.0);
    assert!((at + 0.02 * 5.03).abs() < 1e-3, "{at}");
}

#[test]
fn a_fine_surface_keeps_its_detail_but_a_small_lighting_grid() {
    let mut sim = crate::model3d::relief::Sim::new(10.0, 10.0, 0.5, 4_000_000);
    let cutter = crate::model3d::relief::Cutter::new(ToolKind::EndMill, 0.25, 0.0, sim.grid.cell);
    sim.cut_move(&cutter, &mut [], [5.0, 5.0, -0.5], [5.0, 5.0, -0.5], 0);
    let baked = Baked::new(&sim.grid, Some(&sim), 0.0, 0.5, 10.0, 10.0);
    assert_eq!(baked.nx * baked.ny, sim.grid.data.len());
    assert!(baked.shade.len() <= SHADE_CELLS + SHADE_CELLS / 10, "{}", baked.shade.len());
    assert!(baked.brightness(5.0, 5.0, -0.5) < baked.brightness(1.0, 1.0, 0.0), "the hole is still dark");
    // The quick copy is about the same picture, only coarser.
    let quick = Baked::quick(&sim.grid, 0.0, 0.5, 10.0, 10.0);
    assert!(quick.nx * quick.ny <= SHADE_CELLS + SHADE_CELLS / 10);
    assert!(quick.height(5.0, 5.0) < -0.3 && quick.height(1.0, 1.0) == 0.0);
}

#[test]
fn a_wall_is_exactly_where_the_tool_passed_at_any_zoom() {
    let (sim, a, b) = slanted_cut(-5.0);
    let baked = Baked::new(&sim.grid, Some(&sim), 0.0, 13.0, 100.0, 100.0);
    let len = (b[0] - a[0]).hypot(b[1] - a[1]);
    let (dir, side) = ([(b[0] - a[0]) / len, (b[1] - a[1]) / len], [-(b[1] - a[1]) / len, (b[0] - a[0]) / len]);
    // A hundredth of a cell either side of the edge, all along it: no slope and no stairs.
    let gap = baked.cell * 0.01;
    for k in 0..2000 {
        let s = 5.0 + k as f32 / 2000.0 * (len - 10.0);
        let on = |off: f32| (a[0] + dir[0] * s + side[0] * off, a[1] + dir[1] * s + side[1] * off);
        for sign in [1.0, -1.0] {
            let inside = on(sign * (1.5 - gap));
            let outside = on(sign * (1.5 + gap));
            assert!((baked.height(inside.0, inside.1) + 5.0).abs() < 1e-4, "{s}: floor {}", baked.height(inside.0, inside.1));
            assert_eq!(baked.height(outside.0, outside.1), 0.0, "{s}");
        }
    }
}

#[test]
fn a_wall_faces_the_tool_that_made_it_with_no_stripes() {
    let (sim, a, b) = slanted_cut(-5.0);
    let baked = Baked::new(&sim.grid, Some(&sim), 0.0, 13.0, 100.0, 100.0);
    let len = (b[0] - a[0]).hypot(b[1] - a[1]);
    let (dir, side) = ([(b[0] - a[0]) / len, (b[1] - a[1]) / len], [-(b[1] - a[1]) / len, (b[0] - a[0]) / len]);
    // Halfway down the wall the light never changes along a straight wall.
    let first = baked.brightness(a[0] + dir[0] * 10.0 + side[0] * 1.5, a[1] + dir[1] * 10.0 + side[1] * 1.5, -2.5);
    for k in 0..1000 {
        let s = 10.0 + k as f32 / 1000.0 * (len - 20.0);
        let at = baked.brightness(a[0] + dir[0] * s + side[0] * 1.5, a[1] + dir[1] * s + side[1] * 1.5, -2.5);
        assert!((at - first).abs() < 0.01, "{at} {first} at {s}");
    }
}

#[test]
fn a_step_between_two_depths_is_as_clean_as_a_wall_to_the_top() {
    let mut sim = Sim::new(100.0, 100.0, 13.0, 1_000_000);
    let wide = Cutter::new(ToolKind::EndMill, 12.0, 0.0, sim.grid.cell);
    let thin = Cutter::new(ToolKind::EndMill, 3.0, 0.0, sim.grid.cell);
    sim.cut_move(&wide, &mut [], [20.0, 50.03, -2.0], [80.0, 50.03, -2.0], 0);
    sim.cut_move(&thin, &mut [], [20.0, 50.03, -9.0], [80.0, 50.03, -9.0], 1);
    let baked = Baked::new(&sim.grid, Some(&sim), 0.0, 13.0, 100.0, 100.0);
    // Across both walls on one side, sampled finely at many places along them.
    for k in 0..400 {
        let x = 25.0 + k as f32 * 0.123;
        let h = |off: f32| baked.height(x, 50.03 + off);
        assert!((h(1.49) + 9.0).abs() < 1e-3, "{x}: {}", h(1.49));
        assert!((h(1.51) + 2.0).abs() < 1e-3, "{x}: {}", h(1.51));
        assert!((h(5.99) + 2.0).abs() < 1e-3, "{x}: {}", h(5.99));
        assert_eq!(h(6.01), 0.0, "{x}");
    }
    // The hit on the ledge is level, the deep wall is a wall.
    let flat = baked.brightness(40.0, 53.0, -2.0);
    let wall = baked.brightness(40.0, 51.53, -5.0);
    assert!((flat - wall).abs() > 0.03 || wall < 1.0, "{flat} {wall}");
}

#[test]
fn a_round_tool_keeps_its_round_shape_near_its_edge() {
    let mut sim = Sim::new(100.0, 100.0, 13.0, 1_000_000);
    let ball = Cutter::new(ToolKind::BallNose, 6.0, 0.0, sim.grid.cell);
    sim.cut_move(&ball, &mut [], [20.0, 50.0, -8.0], [80.0, 50.0, -8.0], 0);
    let baked = Baked::new(&sim.grid, Some(&sim), 0.0, 13.0, 100.0, 100.0);
    // Deeper than the ball, so its side is a wall and its floor the shape of the ball.
    let depth_at = |off: f32| baked.height(50.0, 50.0 + off);
    assert!((depth_at(0.0) + 8.0).abs() < 0.01, "{}", depth_at(0.0));
    assert!(depth_at(2.0) > depth_at(0.0), "rising towards its edge");
    assert_eq!(depth_at(3.2), 0.0, "and the top outside it");
}

#[test]
fn with_too_many_moves_the_grid_alone_draws_the_surface() {
    let mut sim = crate::model3d::relief::Sim::new(10.0, 10.0, 0.5, 40_000);
    let cutter = crate::model3d::relief::Cutter::new(crate::model3d::relief::ToolKind::EndMill, 1.0, 0.0, sim.grid.cell);
    // Nothing has cut yet: no moves to look at.
    assert!(crate::model3d::relief::CutIndex::build(&sim).is_none());
    sim.cut_move(&cutter, &mut [], [5.0, 5.0, -0.2], [6.0, 5.0, -0.2], 0);
    assert!(crate::model3d::relief::CutIndex::build(&sim).is_some());
    // A move above the material is not a cut at all.
    let count = sim.moves.len();
    sim.cut_move(&cutter, &mut [], [1.0, 1.0, 0.5], [2.0, 2.0, 0.5], 0);
    assert_eq!(sim.moves.len(), count);
}

#[test]
fn a_removed_piece_stays_removed_on_screen() {
    let mut sim = Sim::new(100.0, 100.0, 13.0, 1_000_000);
    let cutter = Cutter::new(ToolKind::EndMill, 3.0, 0.0, sim.grid.cell);
    let corners = [[30.0, 30.0], [70.0, 30.0], [70.0, 70.0], [30.0, 70.0], [30.0, 30.0]];
    for w in corners.windows(2) {
        sim.cut_move(&cutter, &mut [], [w[0][0], w[0][1], -13.8], [w[1][0], w[1][1], -13.8], 0);
    }
    assert!(sim.remove_waste(50.0, 50.0));
    let baked = Baked::new(&sim.grid, Some(&sim), 0.0, 13.0, 100.0, 100.0);
    // Everywhere inside the cut-out, right up to where the wall of the piece was, is air.
    for k in 0..300 {
        let at = 31.0 + k as f32 * 0.03;
        assert!(baked.is_air(baked.height(at, 50.0)), "{at}: {}", baked.height(at, 50.0));
    }
    // And the outer part keeps its wall where the tool's edge was.
    assert_eq!(baked.height(28.49, 50.0), 0.0);
    assert!(baked.is_air(baked.height(28.51, 50.0)));
}

#[test]
fn a_small_step_at_an_angle_is_as_clean_as_a_big_one() {
    let mut sim = Sim::new(100.0, 100.0, 13.0, 1_000_000);
    let wide = Cutter::new(ToolKind::EndMill, 12.0, 0.0, sim.grid.cell);
    let thin = Cutter::new(ToolKind::EndMill, 3.0, 0.0, sim.grid.cell);
    // Nearly the same depth, so most of the deeper tool's slope never gets below the first.
    let (a, b) = ([20.03f32, 31.07f32], [80.11f32, 57.41f32]);
    let at = |p: [f32; 2], z: f64| [p[0] as f64, p[1] as f64, z];
    sim.cut_move(&wide, &mut [], at(a, -8.0), at(b, -8.0), 0);
    sim.cut_move(&thin, &mut [], at(a, -8.2), at(b, -8.2), 1);
    let baked = Baked::new(&sim.grid, Some(&sim), 0.0, 13.0, 100.0, 100.0);
    let len = (b[0] - a[0]).hypot(b[1] - a[1]);
    let (dir, side) = ([(b[0] - a[0]) / len, (b[1] - a[1]) / len], [-(b[1] - a[1]) / len, (b[0] - a[0]) / len]);
    for k in 0..2000 {
        let s = 8.0 + k as f32 / 2000.0 * (len - 16.0);
        let h = |off: f32| baked.height(a[0] + dir[0] * s + side[0] * off, a[1] + dir[1] * s + side[1] * off);
        assert!((h(1.48) + 8.2).abs() < 1e-3, "{s}: {}", h(1.48));
        assert!((h(1.52) + 8.0).abs() < 1e-3, "{s}: {}", h(1.52));
    }
}

#[test]
fn nothing_is_left_of_a_removed_piece_all_around_it() {
    // A part cut out of the sheet with a rounded, slanted outline, nothing lining up with the grid.
    let mut sim = Sim::new(100.0, 100.0, 13.0, 1_000_000);
    let cutter = Cutter::new(ToolKind::EndMill, 3.0, 0.0, sim.grid.cell);
    let outline: Vec<[f64; 2]> = (0..=720)
        .map(|k| {
            let a = k as f64 / 720.0 * std::f64::consts::TAU;
            let r = 30.0 + 6.0 * (3.0 * a).cos();
            [50.03 + r * a.cos(), 50.07 + r * 0.8 * a.sin()]
        })
        .collect();
    for w in outline.windows(2) {
        sim.cut_move(&cutter, &mut [], [w[0][0], w[0][1], -13.8], [w[1][0], w[1][1], -13.8], 0);
    }
    // The sheet around it comes away.
    assert!(sim.remove_waste(1.0, 1.0));
    let baked = Baked::new(&sim.grid, Some(&sim), 0.0, 13.0, 100.0, 100.0);
    let distance = |x: f32, y: f32| {
        outline
            .windows(2)
            .map(|w| {
                let (a, b) = ([w[0][0] as f32, w[0][1] as f32], [w[1][0] as f32, w[1][1] as f32]);
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let t = (((x - a[0]) * dx + (y - a[1]) * dy) / (dx * dx + dy * dy).max(1e-9)).clamp(0.0, 1.0);
                (a[0] + dx * t - x).hypot(a[1] + dy * t - y)
            })
            .fold(f32::MAX, f32::min)
    };
    // Everywhere the tool passed and all beyond it is air, however finely it's looked at.
    let mut kept = 0;
    for k in 0..720 {
        let a = k as f32 / 720.0 * std::f32::consts::TAU;
        for step in 0..200 {
            let r = 20.0 + step as f32 * 0.15;
            let (x, y) = (50.03 + r * a.cos(), 50.07 + r * 0.8 * a.sin());
            let inside = {
                let rr = 30.0 + 6.0 * (3.0 * a).cos();
                r < rr
            };
            if inside {
                if distance(x, y) > 1.52 {
                    kept += 1;
                    assert!(!baked.is_air(baked.height(x, y)), "the part is still there at {x},{y}");
                }
            } else {
                assert!(baked.is_air(baked.height(x, y)), "a sliver at {x},{y}: {}", baked.height(x, y));
            }
        }
    }
    assert!(kept > 1000);
}
