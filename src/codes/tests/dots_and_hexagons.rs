//! Tests of the codes that aren't squares.

use super::*;
use crate::geom::{bbox, signed_area};

#[test]
fn each_dot_is_a_circle_to_drill() {
    let code = symbol(CodeKind::DotCode, "A-0007");
    let cells = code.drawing.cells();
    let dark = (0..cells.rows()).flat_map(|r| (0..cells.columns()).map(move |c| (c, r))).filter(|(c, r)| cells.is_dark(*c, *r)).count();
    let shapes = code.shapes(&QUIET).unwrap();
    assert_eq!(shapes.paths.len(), dark);
    for dot in &shapes.paths {
        let (lo, hi) = bbox([dot]).unwrap();
        assert!((hi[0] - lo[0] - 0.8).abs() < 1e-9 && (hi[1] - lo[1] - 0.8).abs() < 1e-9);
        assert!(signed_area(&dot.pts) > 0.0);
        let middle = [0, 1].map(|i| (lo[i] + hi[i]) / 2.0);
        assert!(middle.iter().all(|m| (m.fract() - 0.5).abs() < 1e-9), "in the middle of its square");
    }
    let inverted = code.shapes(&INVERTED).unwrap();
    assert_eq!(inverted.paths.len(), dark + 1);
    assert!(inverted.paths[1..].iter().all(|p| signed_area(&p.pts) < 0.0), "left whole in what is cut");
}

/// Dots only ever stand corner to corner, so that the material between two is as wide as said.
#[test]
fn dots_never_stand_side_by_side() {
    for text in ["A-0007", "Hello, World!", "0123456789012345"] {
        let code = symbol(CodeKind::DotCode, text);
        let cells = code.drawing.cells();
        for r in 0..cells.rows() {
            for c in 0..cells.columns() {
                assert!(!cells.is_dark(c, r) || (c + r) % 2 == 0 || cells.columns() % 2 == 0);
                assert!(
                    !(c > 0 && cells.is_dark(c, r) && cells.is_dark(c - 1, r))
                        && !(r > 0 && cells.is_dark(c, r) && cells.is_dark(c, r - 1))
                );
            }
        }
    }
}

#[test]
fn maxi_code_is_hexagons_round_three_rings() {
    let code = symbol(CodeKind::MaxiCode, "A-0007");
    let shapes = code.shapes(&PLAIN).unwrap();
    let height = 32.0 * 3f64.sqrt() / 2.0 + 2.0 / 3f64.sqrt();
    assert!((shapes.width - 30.0).abs() < 1e-9 && (shapes.height - height).abs() < 1e-9);
    let (rings, hexagons): (Vec<_>, Vec<_>) = shapes.paths.iter().partition(|p| p.pts.len() == 128);
    // As wide as the standard has them, and turned so that they enclose rings.
    let wide: Vec<f64> = rings.iter().map(|r| bbox([*r]).unwrap()).map(|(lo, hi)| hi[0] - lo[0]).collect();
    let step = (9.0 - 2.0 / 3f64.sqrt()) / 5.0;
    assert!(wide.iter().enumerate().all(|(k, w)| (w - (9.0 - k as f64 * step)).abs() < 1e-9), "{wide:?}");
    assert!(rings.iter().enumerate().all(|(k, r)| (signed_area(&r.pts) > 0.0) == (k % 2 == 0)));
    // As much dark as there are dark hexagons, all outside the rings.
    let cells = code.drawing.cells();
    let dark = (0..cells.rows()).flat_map(|r| (0..cells.columns()).map(move |c| (c, r))).filter(|(c, r)| cells.is_dark(*c, *r)).count();
    let area: f64 = hexagons.iter().map(|p| signed_area(&p.pts)).sum();
    assert!((area - dark as f64 * 3f64.sqrt() / 2.0).abs() < 1e-6, "{area} for {dark}");
    for p in hexagons.iter().flat_map(|h| &h.pts) {
        assert!((p[0] - 14.5).hypot(p[1] - height / 2.0) > 4.5, "{p:?} in the rings");
    }
}

#[test]
fn no_two_outlines_of_hexagons_share_a_point() {
    for look in [PLAIN, INVERTED] {
        let shapes = symbol(CodeKind::MaxiCode, "A-0007").shapes(&look).unwrap();
        let mut seen = std::collections::HashSet::new();
        for p in shapes.paths.iter().flat_map(|p| &p.pts) {
            assert!(seen.insert(p.map(|v| (v * 1e6).round() as i64)), "{p:?} twice");
        }
    }
}

#[test]
fn rows_of_small_bars_are_as_tall_as_they_must_be() {
    for (kind, tall) in [(CodeKind::Pdf417, 3.0), (CodeKind::MicroPdf417, 2.0)] {
        let code = symbol(kind, "Hello");
        let shapes = code.shapes(&CodeLook { bar_height: 99.0, ..PLAIN }).unwrap();
        assert_eq!(shapes.height, code.drawing.cells().rows() as f64 * tall, "{kind:?}");
    }
}
