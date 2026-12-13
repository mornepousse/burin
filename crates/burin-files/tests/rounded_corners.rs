//! Rounded corners read from files can be found by their shape and put back sharp: the readers
//! cut arcs finely enough, and the corners don't depend on a note kept by Burin.
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used, reason = "a test stops at the first thing wrong")]

use burin_geometry::geom::{RoundedCorner, P};

/// The rounded corner under `at` on the line `pts`, put back sharp: the corner and the radius.
fn sharp_corner(pts: &[P], at: P) -> (P, f64) {
    let rc = RoundedCorner::under(pts, true, at, 0.3).expect("a rounded corner there");
    (rc.corner(), rc.radius())
}

fn near(a: P, b: P) -> bool {
    (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-3
}

#[test]
fn svg_rounded_rectangles_and_arcs() {
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
        <rect x="10" y="10" width="40" height="30" rx="4"/>
        <path d="M 60 10 H 90 V 35 A 5 5 0 0 1 85 40 H 60 Z"/>
        <rect x="10" y="60" width="20" height="20" rx="0.3"/>
    </svg>"#;
    let drawing = burin_files::import::svg::read(svg, 25.4).unwrap();
    let lines: Vec<&Vec<P>> = drawing.objects.iter().flatten().map(|p| &p.pts).collect();
    assert_eq!(lines.len(), 3);
    // The file's y runs down; the drawing's up. Each corner is found wherever it lands.
    let corners = |pts: &Vec<P>| -> Vec<(P, f64)> {
        let (lo, hi) = pts
            .iter()
            .fold(([f64::MAX; 2], [f64::MIN; 2]), |(l, h), p| ([l[0].min(p[0]), l[1].min(p[1])], [h[0].max(p[0]), h[1].max(p[1])]));
        [[lo[0], lo[1]], [hi[0], lo[1]], [hi[0], hi[1]], [lo[0], hi[1]]]
            .iter()
            .filter_map(|c| {
                let along = pts.iter().min_by(|a, b| (a[0] - c[0]).hypot(a[1] - c[1]).total_cmp(&(b[0] - c[0]).hypot(b[1] - c[1])))?;
                RoundedCorner::under(pts, true, *along, 0.3).map(|rc| (rc.corner(), rc.radius()))
            })
            .collect()
    };
    let rect = corners(lines[0]);
    assert_eq!(rect.len(), 4, "the four rounded corners of the rectangle");
    assert!(rect.iter().all(|(_, r)| (r - 4.0).abs() < 0.05));
    let arc = corners(lines[1]);
    assert_eq!(arc.len(), 1, "the one rounded corner of the path");
    assert!((arc[0].1 - 5.0).abs() < 0.05);
    assert_eq!(corners(lines[2]).len(), 4, "small radii too");
}

#[test]
fn dxf_polyline_with_a_bowed_corner() {
    // A 40 by 30 outline whose top right corner is a quarter turn of radius 5 (bulge tan(22.5°)).
    let dxf = "0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\n0\n90\n5\n70\n1\n\
               10\n0\n20\n0\n10\n40\n20\n0\n10\n40\n20\n25\n42\n0.41421356\n10\n35\n20\n30\n10\n0\n20\n30\n\
               0\nENDSEC\n0\nEOF\n";
    let drawing = burin_files::import::dxfin::read(dxf.as_bytes(), true).unwrap();
    let pts = &drawing.shapes[0].path.pts;
    let (corner, r) = sharp_corner(pts, [38.5, 28.5]);
    assert!(near(corner, [40.0, 30.0]), "{corner:?}");
    assert!((r - 5.0).abs() < 0.01);
}
