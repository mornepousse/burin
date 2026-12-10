//! Tests of the light and the colours on the surface.

use super::*;

#[test]
fn the_open_flat_top_keeps_the_wood_colour() {
    let baked = surface(250_000, |x, y| inside(x, y, 4.0, 6.0).then_some(-0.2));
    assert!((brightness_at(&baked, 1.0, 1.0) - 1.0).abs() < 1e-3, "{}", brightness_at(&baked, 1.0, 1.0));
}

#[test]
fn deep_corners_are_darker_than_open_floors() {
    let baked = surface(250_000, |x, y| inside(x, y, 2.0, 8.0).then_some(-0.4));
    let middle = brightness_at(&baked, 5.0, 5.0);
    let corner = brightness_at(&baked, 2.1, 7.9);
    assert!(corner < middle * 0.8, "corner {corner} middle {middle}");
}

#[test]
fn the_wall_facing_the_light_is_brighter_than_the_one_turned_away() {
    let baked = surface(250_000, |x, y| inside(x, y, 3.0, 7.0).then_some(-0.2));
    // The light comes from low X, so it falls on the wall at high X, which faces it.
    let lit_wall = brightness_at(&baked, 7.0, 5.0);
    let dark_wall = brightness_at(&baked, 3.0, 5.0);
    assert!(lit_wall > dark_wall * 1.3, "lit {lit_wall} dark {dark_wall}");
}

#[test]
fn a_wall_casts_its_shadow_away_from_the_light() {
    let baked = surface(250_000, |x, y| inside(x, y, 2.0, 8.0).then_some(-0.4));
    // Just inside the wall nearest the light, compared to the same distance from the far one.
    let shaded = brightness_at(&baked, 2.1, 5.0);
    let sunny = brightness_at(&baked, 7.9, 5.0);
    assert!(shaded < sunny * 0.8, "shaded {shaded} sunny {sunny}");
}

#[test]
fn without_shadow_shading_a_wall_casts_no_shadow() {
    let mut g = Grid::new(10.0, 10.0, 250_000, 0.0);
    for y in 0..g.ny {
        for x in 0..g.nx {
            if inside(x as f64 * g.cell, y as f64 * g.cell, 2.0, 8.0) {
                g.data[y * g.nx + x] = -0.4;
            }
        }
    }
    let plain = Baked::lit_by(&g, None, 0.0, 0.5, 10.0, 10.0, None);
    assert!(plain.shade.iter().all(|s| s[2] == 0.0), "no shadow at all");
    let shaded = brightness_at(&plain, 2.1, 5.0);
    let sunny = brightness_at(&plain, 7.9, 5.0);
    // With shadows, this side is under 0.8 times the other; without, it isn't darker at all.
    assert!(shaded >= sunny * 0.95, "shaded {shaded} sunny {sunny}");
}

#[test]
fn the_light_stays_on_the_job_unless_it_follows_the_viewer() {
    let turned = Camera { yaw: Camera::iso().yaw + std::f32::consts::FRAC_PI_2, ..Camera::iso() };
    assert_eq!(key_light(&turned, false), KEY_LIGHT);
    let start = key_light(&Camera::iso(), true);
    assert!(start.iter().zip(KEY_LIGHT).all(|(a, b)| (a - b).abs() < 1e-6), "the same at the starting view");
    let follows = key_light(&turned, true);
    // A quarter turn of the view takes the light a quarter turn the other way around the job.
    assert!((follows[0] - KEY_LIGHT[1]).abs() < 1e-5 && (follows[1] + KEY_LIGHT[0]).abs() < 1e-5, "{follows:?}");
    assert_eq!(follows[2], KEY_LIGHT[2]);
}

#[test]
fn lit_from_behind_the_thin_floor_of_a_pocket_glows_brighter_than_the_top() {
    let baked = surface(40_000, |x, y| inside(x, y, 3.0, 7.0).then_some(-0.4));
    let lamp = crate::model3d::layers::BoardLayers::backlit(0.5);
    let mut s = scene(&baked);
    s.layers = &lamp;
    let floor = s.colour(s.trace(s.proj.project(5.0, 5.0, -0.4)).unwrap());
    let top = s.colour(s.trace(s.proj.project(1.0, 1.0, 0.0)).unwrap());
    // 0.1 left against 0.5, the light halving every 0.125.
    assert!(floor[0] > top[0] * 2.5, "floor {floor:?} top {top:?}");
}

#[test]
fn the_machined_area_can_take_the_toolpath_colour() {
    let baked = surface(40_000, |x, y| inside(x, y, 3.0, 7.0).then_some(-0.2));
    let tags = vec![0u8; baked.nx * baked.ny];
    let mut s = scene(&baked);
    s.tags = Some(&tags);
    s.machined = Machined::Toolpath;
    s.palette = vec![[220.0, 40.0, 40.0]];
    let floor = s.colour(s.trace(s.proj.project(5.0, 5.0, -0.2)).unwrap());
    assert!(floor[0] > floor[1] * 2.0, "{floor:?}");
    let top = s.colour(s.trace(s.proj.project(1.0, 1.0, 0.0)).unwrap());
    assert!((top[0] - top[1]).abs() < 1.0, "the uncut top keeps its colour: {top:?}");
}

#[test]
fn the_flat_beside_a_wall_is_lit_like_any_other_flat() {
    let sim = cut_pocket(ToolKind::EndMill, 0.5, 0.0, 0.2);
    let baked = Baked::new(&sim.grid, Some(&sim), 0.0, 0.5, 10.0, 10.0);
    let wall = 3.037 - 0.25;
    let (beside, far) = (baked.brightness(wall - 0.6 * baked.cell, 5.0, 0.0), baked.brightness(1.0, 5.0, 0.0));
    assert!((beside - far).abs() < 0.03, "the top's edge isn't shaded round: {beside} {far}");
    let on_wall = baked.brightness(wall, 5.0, -0.1);
    assert!((on_wall - far).abs() > 0.05, "while the wall looks like a wall: {on_wall} {far}");
}

#[test]
fn the_flat_all_around_a_hole_is_lit_evenly_with_no_collar() {
    // Drilled like a real hole: one plunge, deep, on a fine grid.
    let mut sim = crate::model3d::relief::Sim::new(100.0, 100.0, 13.0, 4_000_000);
    let cutter = crate::model3d::relief::Cutter::new(ToolKind::EndMill, 3.175, 0.0, sim.grid.cell);
    sim.cut_move(&cutter, &mut [], [50.013, 50.007, -10.0], [50.013, 50.007, -10.0], 0);
    let baked = Baked::new(&sim.grid, Some(&sim), 0.0, 13.0, 100.0, 100.0);
    let far = baked.brightness(20.0, 20.0, 0.0);
    // Just outside the wall, all the way around, at distances from a fraction of a cell to several.
    let cell = baked.cell;
    for k in 0..720 {
        let a = k as f32 / 720.0 * std::f32::consts::TAU;
        for away in [0.2, 0.5, 1.0, 1.5, 2.0, 3.0] {
            let r = 3.175 / 2.0 + away * cell;
            let (x, y) = (50.013 + r * a.cos(), 50.007 + r * a.sin());
            assert_eq!(baked.height(x, y), 0.0, "still the top at {away} cells");
            let b = baked.brightness(x, y, 0.0);
            assert!((b - far).abs() < 0.02, "{b} against {far}, {away} cells off at {k}");
        }
    }
}
