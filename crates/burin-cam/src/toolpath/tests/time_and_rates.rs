//! Tests of the time a toolpath takes on the machine and of the slower rate near corners, and probes of how long working toolpaths out takes.

use super::*;
use burin_geometry::geom::{circle, rect};

fn cut(p: [f64; 3]) -> Move {
    Move { p, rapid: false, join: false }
}

#[test]
fn estimate_counts_feed_and_rapid() {
    let t = tool("End Mill (0.25 inch)");
    let m = [Move { p: [0.0, 0.0, 0.0], rapid: true, join: false }, Move { p: [100.0, 0.0, 0.0], rapid: false, join: false }];
    // One minute of cutting counts double.
    assert!((estimate_seconds(&m, &t, 200.0, 0.0) - 120.0).abs() < 1e-6);
    let feed = t.feed;
    let plunge = t.plunge;
    let m = [
        Move { p: [0.0, 0.0, 1.0], rapid: true, join: false },
        // A fast move, then down, a pause, and up again at the fast rate.
        Move { p: [200.0, 0.0, 1.0], rapid: true, join: false },
        Move { p: [200.0, 0.0, -plunge], rapid: false, join: false },
        Move { p: [200.0, 0.0, 1.0], rapid: true, join: false },
    ];
    let lift = (plunge + 1.0) / 200.0;
    let down = (plunge + 1.0) / plunge;
    let expected = ((down + lift) * 60.0 * 2.0).trunc() + 60.0 + 3.0;
    assert!((estimate_seconds(&m, &t, 200.0, 3.0) - expected).abs() < 1e-6, "{feed}");
}

#[test]
fn the_time_follows_acceleration() {
    let mut tool = default_tools().remove(0);
    tool.feed = 600.0;
    tool.plunge = 600.0;
    let mv = |x: f64, y: f64| Move { p: [x, y, -1.0], rapid: false, join: false };
    // A straight 100 long at 10 a second: 10 s, plus the time to speed up and slow down.
    let straight = [mv(0.0, 0.0), mv(50.0, 0.0), mv(100.0, 0.0)];
    let t = estimate_moving(&straight, &tool, 6000.0, 0.0, 100.0, 0.0, None);
    assert!((t - (10.0 + 10.0 / 100.0)).abs() < 1e-6, "{t}");
    // A square: it stops at each corner, so it takes longer than its length alone.
    let square = [mv(0.0, 0.0), mv(25.0, 0.0), mv(25.0, 25.0), mv(0.0, 25.0), mv(0.0, 0.0)];
    let t2 = estimate_moving(&square, &tool, 6000.0, 0.0, 100.0, 0.0, None);
    assert!((t2 - (10.0 + 4.0 * 0.1)).abs() < 1e-6, "{t2}");
    // A gentle curve keeps its speed.
    let curve: Vec<Move> = (0..=100)
        .map(|k| {
            let a = k as f64 / 100.0 * 0.5;
            mv(100.0 * a.cos(), 100.0 * a.sin())
        })
        .collect();
    let len: f64 = curve.windows(2).map(|w| (w[1].p[0] - w[0].p[0]).hypot(w[1].p[1] - w[0].p[1])).sum();
    let t3 = estimate_moving(&curve, &tool, 6000.0, 0.0, 100.0, 0.0, None);
    assert!(t3 < len / 10.0 + 0.2, "{t3} vs {}", len / 10.0);
    // A machine slower than the feed caps it.
    let t4 = estimate_moving(&straight, &tool, 6000.0, 300.0, 100.0, 0.0, None);
    assert!((t4 - (20.0 + 5.0 / 100.0)).abs() < 1e-6, "{t4}");
}

#[test]
fn tight_corners_are_cut_slower_and_long_sides_are_not() {
    // A 10 × 10 square at one depth, cut with a 0.25 tool.
    let mut moves = vec![Move { p: [0.0, 0.0, 0.2], rapid: true, join: false }, cut([0.0, 0.0, -0.1])];
    for p in [[10.0, 0.0], [10.0, 10.0], [0.0, 10.0], [0.0, 0.0]] {
        moves.push(cut([p[0], p[1], -0.1]));
    }
    let (out, slow) = slow_corners(&moves, 0.25, 0.5, 1.0);
    assert!(out.len() > moves.len(), "long sides split near the corners");
    let slowed: Vec<&Move> = out.iter().filter(|m| SlowMoves::share_at(Some(&slow), m.p) < 1.0).collect();
    assert!(slowed.iter().any(|m| m.p[0] == 10.0 && m.p[1] == 0.0), "the corner itself");
    // Each slow piece lies within one diameter of a corner.
    for w in out.windows(2) {
        if SlowMoves::share_at(Some(&slow), w[1].p) < 1.0 {
            let mid = [(w[0].p[0] + w[1].p[0]) / 2.0, (w[0].p[1] + w[1].p[1]) / 2.0];
            let near =
                [[10.0, 0.0], [10.0, 10.0], [0.0, 10.0]].iter().any(|c: &[f64; 2]| (mid[0] - c[0]).hypot(mid[1] - c[1]) <= 0.25 + 1e-9);
            assert!(near, "{mid:?}");
        }
    }
    // The plunge keeps its own rate, and the path is the same shape.
    assert!(SlowMoves::share_at(Some(&slow), [0.0, 0.0, -0.1]) == 1.0 || out[1].p == [0.0, 0.0, -0.1]);
    assert_eq!(out.last().unwrap().p, [0.0, 0.0, -0.1]);
}

#[test]
fn wide_curves_keep_their_rate_and_tight_ones_slow_down() {
    let ring = |r: f64| {
        let mut m = vec![Move { p: [r, 0.0, 0.2], rapid: true, join: false }, cut([r, 0.0, -0.1])];
        for k in 1..=72 {
            let a = std::f64::consts::TAU * k as f64 / 72.0;
            m.push(cut([r * a.cos(), r * a.sin(), -0.1]));
        }
        m
    };
    let (_, wide) = slow_corners(&ring(5.0), 0.25, 0.5, 1.0);
    assert!(wide.ends.is_empty(), "a 5 inch circle has no tight corner");
    let (_, tight) = slow_corners(&ring(0.15), 0.25, 0.5, 1.0);
    assert!(tight.ends.len() > 30, "a curve barely wider than the tool is slowed: {}", tight.ends.len());
}

#[test]
fn the_machine_file_lowers_the_rate_near_corners() {
    let t = default_tools().into_iter().next().unwrap();
    let mut moves = vec![Move { p: [0.0, 0.0, 0.2], rapid: true, join: false }, cut([0.0, 0.0, -0.1])];
    for p in [[4.0, 0.0], [4.0, 4.0]] {
        moves.push(cut([p[0], p[1], -0.1]));
    }
    let (moves, slow) = slow_corners(&moves, t.dia, 0.5, 1.0);
    let text = gcode(
        &[PostPath { name: "p", tool: &t, moves: &moves, dwell: 0.0, steps: None, notes: "", slow: Some(&slow) }],
        &PostSettings {
            inches: true,
            job_metric: false,
            origin: [0.0, 0.0],
            z_shift: 0.0,
            scale: 1.0,
            arcs: None,
            blend: None,
            home: M.home(),
            spin_up: 0.0,
        },
    );
    assert!(text.contains(&format!("F{:.1}", t.feed * 0.5)), "{text}");
    assert!(text.contains(&format!("F{:.1}", t.feed)));
}

#[test]
fn the_estimate_counts_slower_corners() {
    let t = default_tools().into_iter().next().unwrap();
    let mut moves = vec![cut([0.0, 0.0, -0.1])];
    for p in [[4.0, 0.0], [4.0, 4.0], [0.0, 4.0], [0.0, 0.0]] {
        moves.push(cut([p[0], p[1], -0.1]));
    }
    let plain = estimate_seconds(&moves, &t, 200.0, 0.0);
    let (split, slow) = slow_corners(&moves, t.dia, 0.5, 1.0);
    assert!((estimate_with(&split, &t, 200.0, 0.0, None) - plain).abs() <= 1.0, "splitting alone changes nothing");
    assert!(estimate_with(&split, &t, 200.0, 0.0, Some(&slow)) > plain);
}

/// Times an offset pocket and a raster pocket on a large invented plate with holes. Run with
/// `cargo test --release time_a_large_pocket -- --ignored --nocapture`.
#[test]
#[ignore = "timing probe: prints durations, run by hand"]
fn time_a_large_pocket() {
    let mut shapes = vec![Path::closed(rect([6.0, 4.0], 12.0, 8.0, 0.0))];
    for i in 0..4 {
        for j in 0..3 {
            shapes.push(Path::closed(circle([1.8 + i as f64 * 2.8, 1.5 + j as f64 * 2.5], 0.6)));
        }
    }
    for raster in [false, true] {
        let mut o = op(OpKind::Pocket, shapes.clone());
        o.raster = raster;
        let start = std::time::Instant::now();
        let moves = generate(&o, M, &SHEET, None).unwrap();
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for m in &moves {
            std::hash::Hash::hash(&m.p.map(f64::to_bits), &mut h);
        }
        eprintln!(
            "POCKET raster={raster} {:.3} s, {} moves, {:x}",
            start.elapsed().as_secs_f64(),
            moves.len(),
            std::hash::Hasher::finish(&h)
        );
    }
}

/// How long toolpaths on many small shapes take:
/// `cargo test --release time_many_shapes -- --ignored --nocapture`.
#[test]
#[ignore = "timing probe: prints durations, run by hand; BURIN_SIDE=<n> sets how many shapes a side"]
fn time_many_shapes() {
    let side = std::env::var("BURIN_SIDE").ok().and_then(|v| v.parse().ok()).unwrap_or(20);
    let mut shapes = Vec::new();
    for i in 0..side * side {
        let c = [0.25 + (i % side) as f64 * 0.5, 0.25 + (i / side) as f64 * 0.5];
        shapes.push(Path::closed(circle(c, 0.2)));
    }
    let big = JobSize::new(side as f64 * 0.5, side as f64 * 0.5, 0.5);
    for kind in [OpKind::Profile, OpKind::Pocket, OpKind::VCarve, OpKind::Drill] {
        let mut o = op(kind, shapes.clone());
        o.tool.dia = 0.125;
        o.stepover = 0.05;
        if kind == OpKind::VCarve {
            o.tool.kind = ToolKind::VBit;
            o.tool.angle = 90.0;
        }
        let start = std::time::Instant::now();
        match generate(&o, M, &big, None) {
            Ok(moves) => eprintln!("{kind:?}, {} shapes: {:.3} s, {} moves", shapes.len(), start.elapsed().as_secs_f64(), moves.len()),
            Err(e) => eprintln!("{kind:?}: {e}"),
        }
    }
}
