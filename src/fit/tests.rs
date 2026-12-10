//! Tests of the fitting.

use super::*;

/// As the person asked: arcs, curves or lines, within the
/// tolerance, sharp corners kept.
#[test]
fn arcs_lines_and_corners_as_asked() {
    // A circle of radius 10 drawn as 400 short pieces, a little rough.
    let pts: Vec<P> = (0..400)
        .map(|i| {
            let t = std::f64::consts::TAU * i as f64 / 400.0;
            let r = 10.0 + if i % 2 == 0 { 0.002 } else { -0.002 };
            [r * t.cos(), r * t.sin()]
        })
        .collect();
    let circle = Path::closed(pts);
    let arcs = fitted_with(&circle, 0.01, FitKind::Arcs, Some(60.0));
    assert!(arcs.closed && arcs.pts.len() < 200, "{}", arcs.pts.len());
    assert!(arcs.pts.iter().all(|p| (p[0].hypot(p[1]) - 10.0).abs() < 0.02));
    // A square with wobbly sides: its four corners stay where they are, sharp.
    let mut sq: Vec<P> = Vec::new();
    for (a, b) in [([0.0, 0.0], [10.0, 0.0]), ([10.0, 0.0], [10.0, 10.0]), ([10.0, 10.0], [0.0, 10.0]), ([0.0, 10.0], [0.0, 0.0])] {
        for k in 0..50 {
            let t = k as f64 / 50.0;
            let wob = if k % 2 == 0 { 0.003 } else { -0.003 };
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            sq.push([a[0] + dx * t - dy / 10.0 * wob, a[1] + dy * t + dx / 10.0 * wob]);
        }
    }
    let square = Path::closed(sq);
    for kind in [FitKind::Lines, FitKind::Arcs] {
        let out = fitted_with(&square, 0.01, kind, Some(60.0));
        for c in [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]] {
            assert!(out.pts.iter().any(|p| (p[0] - c[0]).hypot(p[1] - c[1]) < 0.01), "{kind:?}: corner {c:?} kept");
        }
        assert!(out.pts.len() <= 12, "{kind:?}: straight sides become single lines: {}", out.pts.len());
    }
}

#[test]
fn a_jagged_line_comes_out_smooth_and_close() {
    // A sine drawn with steps, the way a traced picture comes in.
    let pts: Vec<P> = (0..200)
        .map(|i| {
            let x = i as f64 * 0.05;
            [x, (x.sin() * 20.0).round() / 20.0]
        })
        .collect();
    let path = Path { pts: pts.clone(), closed: false };
    let out = fitted(&path, 0.05);
    assert_eq!(out.pts.first(), pts.first());
    assert_eq!(out.pts.last(), pts.last());
    for p in &out.pts {
        assert!((p[1] - p[0].sin()).abs() < 0.15, "{p:?}");
    }
    // Smooth: no sharp turn left between neighbouring pieces.
    for w in out.pts.windows(3) {
        let (a, b) = ([w[1][0] - w[0][0], w[1][1] - w[0][1]], [w[2][0] - w[1][0], w[2][1] - w[1][1]]);
        let turn = (a[0] * b[1] - a[1] * b[0]).atan2(a[0] * b[0] + a[1] * b[1]).abs();
        assert!(turn < 0.6, "{turn}");
    }
}

#[test]
fn a_loop_stays_a_loop() {
    let pts: Vec<P> = (0..90)
        .map(|i| {
            let a = i as f64 * 4.0_f64.to_radians();
            [10.0 * a.cos(), 10.0 * a.sin()]
        })
        .collect();
    let out = fitted(&Path { pts, closed: true }, 0.05);
    assert!(out.closed);
    for p in &out.pts {
        assert!((p[0].hypot(p[1]) - 10.0).abs() < 0.1, "{p:?}");
    }
    let few = Path { pts: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]], closed: true };
    assert_eq!(fitted(&few, 0.1), few, "too few points to change");
}
