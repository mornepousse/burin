//! Tests of the Model menu's tools.

use super::emboss::EMBOSS_SCALE;
use super::*;
use crate::geometry::geom::Path;
use crate::model3d::relief::Grid;

/// Emboss: flat tops come out at the full scaled height, slopes lower, nothing stays nothing,
/// and smoothing blurs the detail by averaging over 7 by 7 cells.
#[test]
fn emboss_follows_the_slopes() {
    let mut g = Grid::new(10.0, 10.0, 10_000, 0.0);
    for iy in 0..g.ny {
        for ix in 0..g.nx {
            let (x, y) = (ix as f64 * g.cell, iy as f64 * g.cell);
            // A flat-topped plateau 1 high from x = 3 to 7, with ramps on both sides down to 0.2.
            if (2.0..8.0).contains(&x) && (2.0..8.0).contains(&y) {
                let ramp = ((x - 2.0).min(8.0 - x)).min(1.0);
                g.data[iy * g.nx + ix] = (0.2 + 0.8 * ramp) as f32;
            }
        }
    }
    let grids = emboss_grids(&g);
    let flat = grids[0][(50.0 / g.cell * 0.1) as usize * g.nx + (5.0 / g.cell) as usize];
    assert!((flat.unwrap() - 1.0).abs() < 1e-5, "flat: upright normal");
    let out = emboss_heights(&grids, &g, EmbossForm::default(), 0.0, 1.0);
    let top = out.sample(5.0, 5.0);
    assert!((top - EMBOSS_SCALE as f32).abs() < 1e-4, "{top}");
    assert!(out.sample(2.5, 5.0) < top, "a slope comes out lower");
    assert_eq!(out.sample(0.5, 0.5), 0.0, "nothing stays nothing");
    // Fully smoothed, the sharp change at the ramp's foot is spread out.
    let soft = emboss_heights(&grids, &g, EmbossForm { scale: EMBOSS_SCALE, smoothness: 1.0 }, 0.0, 1.0);
    let step = |o: &Grid| (o.sample(2.95, 5.0) - o.sample(3.05, 5.0)).abs();
    assert!(step(&soft) < step(&out));
    // Halfway between two grids mixes them evenly.
    let half = emboss_heights(&grids, &g, EmbossForm { scale: 0.5, smoothness: 0.5 }, 0.0, 1.0);
    let i = (5.0 / g.cell) as usize * g.nx + (2.6 / g.cell) as usize;
    let want = (grids[1][i].unwrap() + grids[2][i].unwrap()) / 2.0 * 0.5;
    assert!((half.data[i] - want).abs() < 1e-5);
}

/// A tile 1 wide and 2 tall at the job's corner, climbing from left to right, on a 10 by 10 job.
fn ramp_tile() -> Grid {
    let mut g = Grid::new(10.0, 10.0, 40_000, 0.0);
    for iy in 0..g.ny {
        for ix in 0..g.nx {
            let (x, y) = (ix as f64 * g.cell, iy as f64 * g.cell);
            if x < 1.0 && y < 2.0 {
                g.data[iy * g.nx + ix] = (0.1 + x) as f32;
            }
        }
    }
    g
}

#[test]
fn a_texture_repeats_the_tile_with_spacing_shift_and_mirrors() {
    let tile = ramp_tile();
    let all = vec![true; tile.nx * tile.ny];
    let plain = texture_grid(&tile, TextureForm::default(), [0.0, 0.0], &all).unwrap();
    // Touching tiles: the same climb every 1 across and every 2 up.
    assert!((plain.sample(3.5, 5.0) - plain.sample(0.5, 1.0)).abs() < 0.03);
    assert!(plain.sample(3.95, 0.5) > plain.sample(3.05, 0.5) + 0.5, "each tile climbs left to right");
    // 100% spacing leaves a gap as wide as the tile.
    let spaced = texture_grid(&tile, TextureForm { spacing: [100.0, 0.0], ..Default::default() }, [0.0, 0.0], &all).unwrap();
    assert_eq!(spaced.sample(1.5, 1.0), 0.0, "a gap");
    assert!(spaced.sample(2.5, 1.0) > 0.0, "the next tile");
    // A 50% X shift moves every other row along by half the tile.
    let shifted = texture_grid(&tile, TextureForm { shift: [50.0, 0.0], ..Default::default() }, [0.0, 0.0], &all).unwrap();
    assert!(
        (shifted.sample(0.75, 3.0) - plain.sample(0.25, 3.0)).abs() < 0.03,
        "{} {}",
        shifted.sample(0.75, 3.0),
        plain.sample(0.25, 3.0)
    );
    // The lower right tile of each group mirrored left to right climbs the other way.
    let mirrored = texture_grid(&tile, TextureForm { mirror: [0, 1, 0, 0], ..Default::default() }, [0.0, 0.0], &all).unwrap();
    assert!(mirrored.sample(1.05, 0.5) > mirrored.sample(1.95, 0.5) + 0.5);
    assert!(mirrored.sample(2.95, 0.5) > mirrored.sample(2.05, 0.5) + 0.5, "the next group is as the tile");
    // Overlapping tiles keep the highest.
    let packed = texture_grid(&tile, TextureForm { spacing: [-50.0, 0.0], ..Default::default() }, [0.0, 0.0], &all).unwrap();
    assert!(packed.sample(0.9, 0.5) >= plain.sample(0.9, 0.5) - 0.03);
    // Out of range values are kept within the limits.
    let f = TextureForm { spacing: [-500.0, 300.0], shift: [-5.0, 140.0], mirror: [4, 5, 6, 7] }.clamped();
    assert_eq!(f.spacing, [TEXTURE_SPACING_LEAST, TEXTURE_MOST]);
    assert_eq!(f.shift, [0.0, TEXTURE_MOST]);
    assert_eq!(f.mirror, [0, 1, 2, 3]);
}

#[test]
fn spinning_and_turning_a_triangle() {
    let tri = Path { pts: vec![[5.0, 5.0], [6.0, 5.5], [7.0, 5.0]], closed: false };
    let spun = turned_grid(&tri, false, 10.0, 10.0, 160_000).unwrap();
    assert!((spun.sample(6.0, 5.0) - 0.5).abs() < 0.01, "1 from the left end: the top");
    assert!((spun.sample(5.0, 6.0) - 0.5).abs() < 0.01, "any way round");
    assert!((spun.sample(5.5, 5.0) - 0.25).abs() < 0.01);
    assert_eq!(spun.sample(7.6, 5.0), 0.0, "nothing past its length");
    // Drawn right to left, it still spins about its left end.
    let back = Path { pts: tri.pts.iter().rev().cloned().collect(), closed: false };
    let again = turned_grid(&back, false, 10.0, 10.0, 160_000).unwrap();
    assert!((again.sample(6.0, 5.0) - spun.sample(6.0, 5.0)).abs() < 0.01 || again.sample(6.0, 5.0) > 0.0);
    let turned = turned_grid(&tri, true, 10.0, 10.0, 160_000).unwrap();
    assert!((turned.sample(6.0, 5.0) - 0.5).abs() < 0.01, "on the line: the radius");
    assert!((turned.sample(6.0, 5.3) - 0.4).abs() < 0.02, "a round cross-section: {}", turned.sample(6.0, 5.3));
    assert_eq!(turned.sample(6.0, 5.6), 0.0);
    assert_eq!(turned.sample(4.5, 5.0), 0.0, "nothing past the ends");
    let short = Path { pts: vec![[5.0, 5.0], [5.01, 5.0]], closed: false };
    assert!(turned_grid(&short, true, 10.0, 10.0, 160_000).is_err());
}

#[test]
fn draft_slopes_the_walls_down_to_the_lowest_point() {
    // A block 0.5 high on a base 0.1 high.
    let mut g = Grid::new(10.0, 10.0, 40_000, 0.0);
    for iy in 0..g.ny {
        for ix in 0..g.nx {
            let (x, y) = (ix as f64 * g.cell, iy as f64 * g.cell);
            let base = if (1.0..=9.0).contains(&x) && (1.0..=9.0).contains(&y) { 0.1 } else { 0.0 };
            let block = if (4.0..=6.0).contains(&x) && (4.0..=6.0).contains(&y) { 0.5 } else { base };
            g.data[iy * g.nx + ix] = block;
        }
    }
    let d = draft_grid(&g, 45.0);
    assert!((d.sample(5.0, 5.0) - 0.5).abs() < 1e-3, "the top stays");
    // 45 degrees: 0.2 out from the wall it has come down 0.2.
    assert!((d.sample(6.2, 5.0) - 0.3).abs() < 0.03, "{}", d.sample(6.2, 5.0));
    assert!((d.sample(7.0, 5.0) - 0.1).abs() < 1e-3, "down to the base");
    assert_eq!(d.sample(0.5, 0.5), 0.0, "nothing below the lowest point is made");
    assert_eq!(draft_grid(&g, 0.0).data, g.data);
    assert_eq!(draft_grid(&g, 70.0).data, g.data, "over 65 degrees isn't worked out");
}

#[test]
fn slices_cover_the_model_from_its_lowest_point() {
    assert_eq!(slice_bands(0.0, 1.0, 0.5), vec![(0.0, 0.5), (0.5, 1.0)], "exactly two");
    let b = slice_bands(0.2, 1.0, 0.3);
    assert_eq!(b.len(), 3, "one more for what's left: {b:?}");
    assert!((b[2].0 - 0.8).abs() < 1e-9);
    assert!(slice_bands(0.0, 1.0, 0.0).is_empty());
    // Boards of their own thicknesses, the last one over again.
    assert_eq!(board_bands(0.0, 1.0, &[0.5, 0.25]), vec![(0.0, 0.5), (0.5, 0.75), (0.75, 1.0)]);
    assert_eq!(board_bands(0.0, 1.0, &[0.75]).len(), 2);
    assert!(board_bands(0.0, 1.0, &[0.5, 0.0]).is_empty() && board_bands(0.0, 1.0, &[]).is_empty());
    let mut g = Grid::new(2.0, 2.0, 400, 0.0);
    g.data[0] = 0.9;
    g.data[1] = 0.3;
    let s = slice_of(&g, 0.5, 1.0);
    assert!((s.data[0] - 0.4).abs() < 1e-6 && s.data[1] == 0.0, "below the slice: nothing");
    let s = slice_of(&g, 0.0, 0.5);
    assert!((s.data[0] - 0.5).abs() < 1e-6 && (s.data[1] - 0.3).abs() < 1e-6, "cut at the top");
}

#[test]
fn an_offset_is_what_a_ball_would_see() {
    // A flat square 0.5 high in the middle of a 10 x 10 grid.
    let mut g = Grid::new(10.0, 10.0, 40_000, 0.0);
    for iy in 0..g.ny {
        for ix in 0..g.nx {
            let (x, y) = (ix as f64 * g.cell, iy as f64 * g.cell);
            if (3.0..=7.0).contains(&x) && (3.0..=7.0).contains(&y) {
                g.data[iy * g.nx + ix] = 0.5;
            }
        }
    }
    let up = offset_grid(&g, 0.4);
    assert!((up.sample(5.0, 5.0) - 0.9).abs() < 1e-3, "the top goes up by the distance: {}", up.sample(5.0, 5.0));
    // Beside the edge, as high as the ball's side: 0.5 + sqrt(0.4² - 0.3²).
    let side = 0.5 + (0.16f64 - 0.09).sqrt();
    assert!((up.sample(7.3, 5.0) as f64 - side).abs() < 0.03, "{}", up.sample(7.3, 5.0));
    assert_eq!(up.sample(7.6, 5.0), 0.0, "nothing past the distance");
    let down = offset_grid(&g, -0.2);
    assert!((down.sample(5.0, 5.0) - 0.3).abs() < 1e-3, "inward the top comes down: {}", down.sample(5.0, 5.0));
    assert_eq!(down.sample(7.5, 5.0), 0.0, "and nothing grows");
    assert!(down.sample(6.98, 5.0) < 0.3, "the edge drops away");
}

#[test]
fn smoothing_softens_a_step_by_the_share_asked() {
    let mut g = Grid::new(10.0, 10.0, 10_000, 0.0);
    for iy in 0..g.ny {
        for ix in 0..g.nx {
            g.data[iy * g.nx + ix] = if (ix as f64 * g.cell) < 5.0 { 1.0 } else { 0.2 };
        }
    }
    let edge = (5.0 / g.cell) as usize;
    let row = g.ny / 2 * g.nx;
    let before = g.data[row + edge - 1];
    let half = smoothed(&g, 0.5, true);
    let full = smoothed(&g, 1.0, true);
    let next_to = half.data[row + edge - 1];
    assert!(next_to < before && next_to > full.data[row + edge - 1], "{before} {next_to}");
    assert_eq!(smoothed(&g, 0.0, true).data, g.data, "nothing at 0%");
    let mut holed = g.clone();
    holed.data[row + 2] = 0.0;
    assert_eq!(smoothed(&holed, 1.0, true).data[row + 2], 0.0, "empty stays empty");
}

#[test]
fn a_grid_becomes_a_surface_and_an_outline() {
    let mut g = Grid::new(10.0, 10.0, 10_000, 0.0);
    for iy in 0..g.ny {
        for ix in 0..g.nx {
            let (x, y) = (ix as f64 * g.cell, iy as f64 * g.cell);
            if (2.0..6.0).contains(&x) && (3.0..7.0).contains(&y) {
                g.data[iy * g.nx + ix] = 0.5;
            }
        }
    }
    let (map, top) = surface_from(&g).unwrap();
    assert!((top - 0.5).abs() < 1e-6);
    assert_eq!(map.value(4.0, 5.0), Some(1.0));
    assert_eq!(map.value(8.0, 8.0), None, "nothing outside");
    let outline = outline_of(&g);
    assert_eq!(outline.len(), 1);
    let (lo, hi) = crate::geometry::geom::bbox(outline.iter()).unwrap();
    assert!(
        (lo[0] - 2.0).abs() < 0.2 && (hi[0] - 6.0).abs() < 0.2 && (lo[1] - 3.0).abs() < 0.2 && (hi[1] - 7.0).abs() < 0.2,
        "{lo:?} {hi:?}"
    );
    assert!(surface_from(&Grid::new(10.0, 10.0, 100, 0.0)).is_none());
}

/// The section of a model: a bump in the middle of the line stands off it by its height.
#[test]
fn a_section_stands_the_heights_off_the_line() {
    let mut grid = Grid::new(100.0, 100.0, 10_000, 0.0);
    for y in 0..grid.ny {
        for x in 0..grid.nx {
            let (px, py) = (x as f64 * grid.cell, y as f64 * grid.cell);
            if (px - 50.0).hypot(py - 50.0) < 10.0 {
                grid.data[y * grid.nx + x] = 5.0;
            }
        }
    }
    let path = section_path(&grid, [10.0, 50.0], [90.0, 50.0]).unwrap();
    let top = path.pts.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
    assert!((top - 55.0).abs() < 1e-6, "the bump 5 high above the line: {top}");
    assert!((path.pts[0][1] - 50.0).abs() < 1e-9 && (path.pts[path.pts.len() - 1][0] - 90.0).abs() < 1e-9);
}
