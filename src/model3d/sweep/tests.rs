//! Tests of the sweep and of extruding along rails.

use super::extrude::extrude_grid;
use super::extrude_form::WEAVE_OVER;
use super::weave::weave_crossings;
use super::*;
use crate::geometry::geom::{Path, P};
use crate::model3d::relief::Grid;

fn line(a: P, b: P) -> Path {
    Path::open(vec![a, b])
}

/// An arch over 1 wide and 0.5 high.
fn arch() -> Path {
    Path::open(
        (0..=20)
            .map(|k| {
                let u = k as f64 / 20.0;
                [u, 0.5 * (std::f64::consts::PI * u).sin()]
            })
            .collect(),
    )
}

/// A section 1 wide and 0.5 high, rounded.
fn bump() -> Path {
    arch()
}

/// A bump 1 long and 0.6 wide, highest at its middle, standing at (3, 3).
fn bead() -> Piece {
    let mut g = Grid::new(10.0, 10.0, 40_000, 0.0);
    for iy in 0..g.ny {
        for ix in 0..g.nx {
            let (x, y) = (ix as f64 * g.cell - 3.5, iy as f64 * g.cell - 3.3);
            let r = (x / 0.5).powi(2) + (y / 0.3).powi(2);
            if r < 1.0 {
                g.data[iy * g.nx + ix] = (0.4 * (1.0 - r).sqrt()) as f32;
            }
        }
    }
    Piece::from_grid(g).unwrap()
}

#[test]
fn a_component_is_repeated_along_a_rail() {
    let p = bead();
    assert!((p.length - 1.0).abs() < 0.12 && (p.width - 0.6).abs() < 0.12, "{} × {}", p.length, p.width);
    let like = Grid::new(10.0, 10.0, 40_000, 0.0);
    let rail = line([1.0, 5.0], [7.0, 5.0]);
    let g = extrude_with(&[rail], &[], Some(&p), &ExtrudeForm::default(), &like).unwrap();
    // Six copies exactly: high in the middle of each, low where two meet.
    let step = 6.0 / (6.0 / p.length).round();
    assert!(g.sample(1.0 + step * 0.5, 5.0) > 0.3, "{}", g.sample(1.0 + step * 0.5, 5.0));
    assert!(g.sample(1.0 + step * 2.5, 5.0) > 0.3);
    assert!(g.sample(1.0 + step * 2.0, 5.0) < 0.25, "{}", g.sample(1.0 + step * 2.0, 5.0));
    assert_eq!(g.sample(4.0, 5.6), 0.0, "its own width across");
    // Not tiled: one copy stretched over the whole rail, highest at the middle only.
    let one = extrude_with(&[line([1.0, 5.0], [7.0, 5.0])], &[], Some(&p), &ExtrudeForm { tile: false, ..ExtrudeForm::default() }, &like)
        .unwrap();
    assert!(one.sample(4.0, 5.0) > 0.3 && one.sample(1.0 + step * 2.0, 5.0) > 0.25);
}

#[test]
fn a_section_runs_along_a_rail_at_its_own_size() {
    let like = Grid::new(10.0, 10.0, 40_000, 0.0);
    let rail = line([2.0, 5.0], [8.0, 5.0]);
    let g = extrude_grid(&[rail], &[bump()], &ExtrudeForm::default(), &like).unwrap();
    assert!((g.sample(5.0, 5.0) - 0.5).abs() < 0.03, "its own height on the rail: {}", g.sample(5.0, 5.0));
    assert!(g.sample(5.0, 5.4) > 0.0 && g.sample(5.0, 5.6) == 0.0, "its own width, 1 across");
    assert_eq!(g.sample(9.0, 5.0), 0.0, "an open rail ends square");
}

#[test]
fn sharp_corners_fill_the_outside_of_a_corner() {
    let like = Grid::new(10.0, 10.0, 90_000, 0.0);
    let square = Path::closed(vec![[2.0, 2.0], [8.0, 2.0], [8.0, 8.0], [2.0, 8.0]]);
    let sharp = extrude_grid(std::slice::from_ref(&square), &[bump()], &ExtrudeForm::default(), &like).unwrap();
    let round = extrude_grid(&[square], &[bump()], &ExtrudeForm { sharp_corners: false, ..ExtrudeForm::default() }, &like).unwrap();
    // Just outside the corner, along the diagonal.
    let (x, y) = (8.3, 8.3);
    assert!(sharp.sample(x, y) > round.sample(x, y) + 0.05, "{} vs {}", sharp.sample(x, y), round.sample(x, y));
}

#[test]
fn weaving_alternates_over_and_under() {
    let like = Grid::new(10.0, 10.0, 90_000, 0.0);
    let a = Path::closed(crate::geometry::geom::circle([4.0, 5.0], 2.5));
    let b = Path::closed(crate::geometry::geom::circle([6.0, 5.0], 2.5));
    let crossings = weave_crossings(&[a.clone(), b.clone()]);
    assert_eq!(crossings[0].len(), 2);
    assert_ne!(crossings[0][0].1, crossings[0][1].1, "over then under along one rail");
    // Where they cross, the other rail does the opposite.
    assert!(crossings[0].iter().all(|c| crossings[1].iter().filter(|d| d.1 == c.1).count() == 1));
    let woven = extrude_grid(&[a.clone(), b.clone()], &[bump()], &ExtrudeForm { weave: true, ..ExtrudeForm::default() }, &like).unwrap();
    let flat = extrude_grid(&[a, b], &[bump()], &ExtrudeForm::default(), &like).unwrap();
    let top = |g: &Grid| g.data.iter().copied().fold(0.0f32, f32::max);
    assert!((top(&woven) - 0.5 * WEAVE_OVER as f32).abs() < 0.03, "raised to 130% where it goes over: {}", top(&woven));
    assert!((top(&flat) - 0.5).abs() < 0.03);
}

#[test]
fn a_section_hangs_between_two_rails() {
    let like = Grid::new(10.0, 10.0, 40_000, 0.0);
    // Rails 2 apart at the start, 4 apart at the end.
    let (a, b) = (line([1.0, 4.0], [9.0, 3.0]), line([1.0, 6.0], [9.0, 7.0]));
    let form = SweepForm::default();
    let g = sweep_grid(&a, &b, &[arch()], &form, &like).unwrap();
    let h_start = g.sample(1.2, 5.0);
    let h_end = g.sample(8.8, 5.0);
    assert!((h_start - 0.5 * 2.0).abs() < 0.08, "scaled with a width of 2: {h_start}");
    assert!((h_end - 0.5 * 4.0).abs() < 0.12, "and of 4: {h_end}");
    assert!(g.sample(5.0, 4.1) < g.sample(5.0, 5.0), "lower at the rails than between");
    assert_eq!(g.sample(5.0, 9.0), 0.0, "nothing outside the rails");
    // Without scaling, the arch keeps its own height.
    let plain = sweep_grid(&a, &b, &[arch()], &SweepForm { scale_with_width: false, ..SweepForm::default() }, &like).unwrap();
    assert!((plain.sample(8.8, 5.0) - 0.5).abs() < 0.05);
    // Scale to exact height.
    let exact = sweep_grid(&a, &b, &[arch()], &SweepForm { exact_height: true, height: 0.3, ..SweepForm::default() }, &like).unwrap();
    assert!((exact.data.iter().copied().fold(0.0f32, f32::max) - 0.3).abs() < 1e-5);
}

#[test]
fn sections_blend_along_the_rails_and_the_centre_fills() {
    let like = Grid::new(10.0, 10.0, 40_000, 0.0);
    let (a, b) = (line([1.0, 4.0], [9.0, 4.0]), line([1.0, 6.0], [9.0, 6.0]));
    let flat_low = Path::open(vec![[0.0, 0.0], [0.0, 0.2], [1.0, 0.2], [1.0, 0.0]]);
    let flat_high = Path::open(vec![[0.0, 0.0], [0.0, 0.8], [1.0, 0.8], [1.0, 0.0]]);
    let form = SweepForm { scale_with_width: false, ..SweepForm::default() };
    let g = sweep_grid(&a, &b, &[flat_low, flat_high], &form, &like).unwrap();
    assert!((g.sample(1.1, 5.0) - 0.2).abs() < 0.03 && (g.sample(8.9, 5.0) - 0.8).abs() < 0.03 && (g.sample(5.0, 5.0) - 0.5).abs() < 0.03);
    // A ring between two closed squares, filled in the middle at the height along the inner one.
    let outer = Path::closed(vec![[1.0, 1.0], [9.0, 1.0], [9.0, 9.0], [1.0, 9.0]]);
    let inner = Path::closed(vec![[3.0, 3.0], [7.0, 3.0], [7.0, 7.0], [3.0, 7.0]]);
    // Heights are measured from the line between a section's two ends: a plateau 0.4 high.
    let ramp = Path::open(vec![[0.0, 0.0], [0.0, 0.4], [1.0, 0.4], [1.0, 0.0]]);
    let ring = SweepForm { scale_with_width: false, fill_centre: true, ..SweepForm::default() };
    let g = sweep_grid(&outer, &inner, &[ramp], &ring, &like).unwrap();
    assert!((g.sample(5.0, 5.0) - 0.4).abs() < 0.05, "the middle filled to the inner edge: {}", g.sample(5.0, 5.0));
}
