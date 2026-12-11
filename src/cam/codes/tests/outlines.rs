//! Tests of the outlines: clean, and around the right squares.

use super::super::cells::Cells;
use super::super::outline::outlines;
use super::*;
use crate::geometry::geom::{bbox, inside_even_odd, signed_area, Path};

/// The outlines of squares drawn as rows of `#`, one unit wide.
fn drawn(rows: &[&str]) -> Vec<Path> {
    let cells = Cells::new(rows[0].len(), rows.len(), |x, y| rows[y].as_bytes()[x] == b'#');
    let places = |n: usize| (0..=n).map(|k| k as f64).collect::<Vec<f64>>();
    let paths = outlines(&cells, &places(cells.columns()), &places(cells.rows()), 1.0);
    for (y, row) in rows.iter().rev().enumerate() {
        for (x, c) in row.bytes().enumerate() {
            assert_eq!(inside_even_odd(&paths, [x as f64 + 0.5, y as f64 + 0.5]), c == b'#', "{x} {y}");
        }
    }
    assert_clean(&paths);
    paths
}

/// No point twice, in an outline or in two, and a corner at each of them.
fn assert_clean(paths: &[Path]) {
    let mut seen = std::collections::HashSet::new();
    for path in paths {
        assert!(path.closed && path.pts.len() >= 4);
        for p in &path.pts {
            assert!(seen.insert(p.map(f64::to_bits)), "{p:?} twice");
        }
        for k in 0..path.pts.len() {
            let [a, b, c] = [0, 1, 2].map(|i| path.pts[(k + i) % path.pts.len()]);
            let turn = (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]);
            assert!(turn.abs() > 1e-9, "{b:?} isn't a corner");
        }
    }
}

#[test]
fn neighbours_become_one_outline() {
    let paths = drawn(&["##.", ".#."]);
    assert_eq!(paths.len(), 1);
    assert_eq!(signed_area(&paths[0].pts), 3.0, "anticlockwise");
    assert_eq!(paths[0].pts.len(), 6);
}

#[test]
fn a_hole_goes_the_other_way_round() {
    let paths = drawn(&["###", "#.#", "###"]);
    let mut areas: Vec<f64> = paths.iter().map(|p| signed_area(&p.pts)).collect();
    areas.sort_by(f64::total_cmp);
    assert_eq!(areas, [-1.0, 9.0]);
}

#[test]
fn squares_that_touch_by_a_corner_come_apart() {
    assert_eq!(drawn(&["#.", ".#"]).len(), 2);
    assert_eq!(drawn(&[".#", "#."]).len(), 2);
    // Both corners of the middle square, and the same outline on both sides of a corner.
    assert_eq!(drawn(&["#.#", ".#.", "#.#"]).len(), 5);
    assert_eq!(drawn(&["###", "#.#", "##.", "..."]).len(), 1);
    // Two holes that touch open into one.
    assert_eq!(drawn(&["####", "#.##", "##.#", "####"]).len(), 2);
}

#[test]
fn every_code_is_drawn_clean() {
    for (kind, text) in [
        (CodeKind::Qr, "https://example.org/a/rather/long/address?with=things"),
        (CodeKind::DataMatrix, "A-0007 and more"),
        (CodeKind::Code128, "A-0007"),
        (CodeKind::Code39, "A-0007"),
        (CodeKind::Ean13, "400638133393"),
        (CodeKind::Ean8, "7351353"),
        (CodeKind::UpcA, "03600029145"),
        (CodeKind::Itf, "0007"),
    ] {
        for look in [PLAIN, QUIET, INVERTED, CodeLook { quiet_zone: false, ..INVERTED }] {
            let shapes = symbol(kind, text).shapes(&look).unwrap();
            assert_clean(&shapes.paths);
            let (lo, hi) = bbox(&shapes.paths).unwrap();
            assert!(lo[0] >= 0.0 && lo[1] >= 0.0 && hi[0] <= shapes.width && hi[1] <= shapes.height, "{kind:?}");
            if look.inverted {
                assert_eq!((lo, hi), ([0.0; 2], [shapes.width, shapes.height]), "the border goes all round");
            }
        }
    }
}

#[test]
fn the_size_is_the_whole_width_or_one_square() {
    let code = symbol(CodeKind::Qr, "A-0007");
    assert_eq!(code.columns(), 21);
    let wide = CodeLook { size: CodeSize::Width(58.0), ..QUIET };
    let shapes = code.shapes(&wide).unwrap();
    assert_eq!((shapes.width, shapes.height, shapes.module), (58.0, 58.0, 2.0));
    assert_eq!(code.module(&wide), 2.0);
    assert_eq!(code.width_for_module(2.0, &QUIET), 58.0);
    assert_eq!(code.width_for_module(2.0, &PLAIN), 42.0);
    assert!(shapes.lets_through(1.9) && !shapes.lets_through(2.0) && !shapes.lets_through(3.0));

    let bars = symbol(CodeKind::Ean13, "4006381333931").shapes(&PLAIN).unwrap();
    assert_eq!((bars.width, bars.height), (95.0, 20.0));
    let bars = symbol(CodeKind::Ean13, "4006381333931").shapes(&INVERTED).unwrap();
    assert_eq!((bars.width, bars.height), (113.0, 22.0), "a border above and below too");
}

#[test]
fn a_size_that_is_none_is_refused() {
    let (qr, bars) = (symbol(CodeKind::Qr, "a"), symbol(CodeKind::Code128, "a"));
    for size in [0.0, -1.0, f64::NAN, f64::INFINITY, 1e300] {
        assert_eq!(qr.shapes(&CodeLook { size: CodeSize::Width(size), ..PLAIN }), Err(CodeError::Size));
        assert_eq!(qr.shapes(&CodeLook { size: CodeSize::Module(size), ..PLAIN }), Err(CodeError::Size));
        assert_eq!(bars.shapes(&CodeLook { bar_height: size, ..PLAIN }), Err(CodeError::Size));
        assert!(qr.shapes(&CodeLook { bar_height: size, ..PLAIN }).is_ok(), "a QR code has no bars");
    }
}
