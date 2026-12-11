//! Tests of the sketch carving.

use super::runs::length;
use super::*;

fn source(hatching: bool) -> PhotoSource {
    PhotoSource { at: [1.0, 2.0], size: [10.0, 10.0], sketch: true, hatching, ..PhotoSource::default() }
}

/// A black disc on white, its middle in the picture's, three tenths of its width across its half.
fn disc() -> Shades {
    let n = 200;
    let dark = (0..n * n)
        .map(|i| {
            let (x, y) = ((i % n) as f64 - 99.5, (i / n) as f64 - 99.5);
            if x.hypot(y) < 60.0 {
                1.0
            } else {
                0.0
            }
        })
        .collect();
    Shades { w: n, h: n, dark, faces: Vec::new() }
}

#[test]
fn a_discs_outline_is_drawn_all_round() {
    let runs = strokes(&source(false), &disc(), 0.1, 0.2, 45.0, &|_| true);
    let total: f64 = runs.iter().map(length).sum();
    let round = std::f64::consts::TAU * 3.0;
    assert!(total > round * 0.85 && total < round * 1.15, "{total} for {round}");
    for (p, d) in runs.iter().flatten() {
        let r = (p[0] - 6.0).hypot(p[1] - 7.0);
        assert!((r - 3.0).abs() < 0.15, "on the edge: {r}");
        assert!(*d > 0.0 && *d <= 0.1 + crate::geometry::geom::SAME);
    }
    // Each stroke starts and ends fine.
    for r in &runs {
        assert!(r[0].1 < 0.03 && r[r.len() - 1].1 < 0.03, "{:?}", r[0]);
    }
}

#[test]
fn the_dark_is_hatched_and_the_light_left_alone() {
    let runs = strokes(&source(true), &disc(), 0.1, 0.2, 45.0, &|_| true);
    let outline = strokes(&source(false), &disc(), 0.1, 0.2, 45.0, &|_| true);
    assert!(runs.len() > outline.len() + 50);
    for (p, _) in runs.iter().flatten() {
        assert!((p[0] - 6.0).hypot(p[1] - 7.0) < 3.2, "{p:?}");
    }
    let mut light = source(true);
    light.light_deep = true;
    let runs = strokes(&light, &disc(), 0.1, 0.2, 45.0, &|_| true);
    assert!(runs.iter().flatten().any(|(p, _)| (p[0] - 6.0).hypot(p[1] - 7.0) > 4.0));
}

#[test]
fn chosen_shapes_keep_the_strokes_inside() {
    let runs = strokes(&source(true), &disc(), 0.1, 0.2, 45.0, &|p| p[0] < 6.0);
    assert!(!runs.is_empty());
    assert!(runs.iter().flatten().all(|(p, _)| p[0] < 6.0));
}

#[test]
fn the_same_picture_gives_the_same_strokes() {
    let go = || strokes(&source(true), &disc(), 0.1, 0.2, 45.0, &|_| true);
    assert_eq!(go(), go());
}

#[test]
fn a_dome_is_outlined_and_shaded_away_from_the_light() {
    let mut g = Grid::new(10.0, 10.0, 40_000, 0.0);
    for i in 0..g.data.len() {
        let (x, y) = ((i % g.nx) as f64 * g.cell - 5.0, (i / g.nx) as f64 * g.cell - 5.0);
        g.data[i] = (9.0 - x * x - y * y).max(0.0).sqrt() as f32 * 0.1;
    }
    let shades = shades_of_model(&g);
    // Toward the bottom right it is dark, toward the top left lit, and the ground is white.
    assert!(shades.at(0.65, 0.35) > 0.4, "{}", shades.at(0.65, 0.35));
    assert!(shades.at(0.35, 0.65) < 0.05 && shades.at(0.05, 0.05) < 0.05);
    let (at, size) = model_source(&g);
    let src = PhotoSource { at, size, ..source(true) };
    let runs = strokes(&src, &shades, 0.1, 0.2, 45.0, &|_| true);
    let on_rim = runs.iter().flatten().filter(|(p, _)| ((p[0] - 5.0).hypot(p[1] - 5.0) - 3.0).abs() < 0.25).count();
    assert!(on_rim > 20, "{on_rim}");
    assert!(runs.iter().flatten().all(|(p, _)| (p[0] - 5.0).hypot(p[1] - 5.0) < 3.4));
}

#[test]
fn nothing_to_draw_gives_no_strokes() {
    let white = Shades { w: 50, h: 50, dark: vec![0.0; 2500], faces: Vec::new() };
    assert!(strokes(&source(true), &white, 0.1, 0.2, 45.0, &|_| true).is_empty());
    let tiny = Shades { w: 1, h: 1, dark: vec![1.0], faces: Vec::new() };
    let _ = strokes(&source(true), &tiny, 0.1, 0.2, 45.0, &|_| true);
}
