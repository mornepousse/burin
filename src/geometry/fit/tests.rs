//! Tests of the fitting: shapes whose true line is known, drawn as short straight sides.

use super::*;
use crate::geometry::bezier::sample;

/// A tolerance of five hundredths, as the window starts with.
const TOL: f64 = 0.05;

fn how(kind: FitKind) -> FitHow {
    FitHow { kind, tol: TOL, corner: Some(25.0) }
}

/// Points round a circle, in degrees, both ends included.
fn round(c: P, r: f64, start: f64, sweep: f64, sides: usize) -> Vec<P> {
    (0..=sides)
        .map(|i| {
            let a = (start + sweep * i as f64 / sides as f64).to_radians();
            [c[0] + r * a.cos(), c[1] + r * a.sin()]
        })
        .collect()
}

fn ring(r: f64, sides: usize) -> Path {
    let mut pts = round([50.0, 50.0], r, 0.0, 360.0, sides);
    pts.pop();
    Path::closed(pts)
}

/// A 100 by 60 plate, its corners rounded, each rounding drawn as so many sides.
fn plate(r: f64, sides: usize) -> Vec<P> {
    [([100.0 - r, r], -90.0), ([100.0 - r, 60.0 - r], 0.0), ([r, 60.0 - r], 90.0), ([r, r], 180.0)]
        .into_iter()
        .flat_map(|(c, start)| round(c, r, start, 90.0, sides))
        .collect()
}

/// Sharp corners, one rounded corner, and half a circle cut out of the top.
fn bracket(sides: usize) -> Vec<P> {
    let mut pts = vec![[0.0, 0.0], [80.0, 0.0]];
    pts.extend(round([70.0, 50.0], 10.0, 0.0, 90.0, sides));
    pts.extend(round([40.0, 60.0], 12.0, 0.0, -180.0, 2 * sides));
    pts.push([0.0, 60.0]);
    pts
}

/// The sides of a loop cut into steps of half a millimetre, each point then moved at random.
fn rough(pts: &[P], by: f64) -> Vec<P> {
    let mut seed = 12345u64;
    let mut shake = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        by * ((seed >> 33) as f64 / (1u64 << 30) as f64 - 1.0)
    };
    let n = pts.len();
    (0..n)
        .flat_map(|i| {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            let steps = ((b[0] - a[0]).hypot(b[1] - a[1]) / 0.5).ceil().max(1.0);
            (0..steps as usize).map(move |k| [a[0] + (b[0] - a[0]) * k as f64 / steps, a[1] + (b[1] - a[1]) * k as f64 / steps])
        })
        .map(|p| [p[0] + shake(), p[1] + shake()])
        .collect()
}

/// No bend where the curve says it is smooth: the ways in and out, by its handles or along its
/// straight sides, are in line.
fn assert_smooth(f: &Fitted) {
    let n = f.anchors.len();
    for (k, a) in f.anchors.iter().enumerate().filter(|a| a.1.smooth) {
        let (p, q) = (f.anchors[(k + n - 1) % n], f.anchors[(k + 1) % n]);
        let (from, to) = (if a.back == a.at { p.at } else { a.back }, if a.on == a.at { q.at } else { a.on });
        let (u, w) = ([a.at[0] - from[0], a.at[1] - from[1]], [to[0] - a.at[0], to[1] - a.at[1]]);
        let turn = (u[0] * w[1] - u[1] * w[0]).atan2(u[0] * w[0] + u[1] * w[1]).abs().to_degrees();
        assert!(turn < 0.1, "bends {turn} degrees at {:?}", a.at);
    }
}

fn corners(f: &Fitted) -> Vec<P> {
    f.anchors.iter().filter(|a| !a.smooth).map(|a| a.at).collect()
}

#[test]
fn a_circle_comes_back_as_a_circle() {
    for sides in [24, 36, 72, 400] {
        let Some(Whole::Circle(c)) = fitted(&ring(20.0, sides), how(FitKind::Arcs)).whole else { panic!("{sides} sides") };
        assert!((c.r - 20.0).abs() < 1e-6 && (c.c[0] - 50.0).abs() < 1e-6, "{c:?}");
    }
    let shaken = Path::closed(rough(&ring(20.0, 400).pts, 0.02));
    let Some(Whole::Circle(c)) = fitted(&shaken, how(FitKind::Arcs)).whole else { panic!("a rough one too") };
    assert!((c.r - 20.0).abs() < 0.01, "{c:?}");
}

#[test]
fn an_open_arc_comes_back_as_an_arc_with_the_same_ends() {
    let pts = round([0.0, 0.0], 30.0, 20.0, 100.0, 12);
    let f = fitted(&Path::open(pts.clone()), how(FitKind::Arcs));
    let Some(Whole::Arc { circle, start, sweep }) = f.whole else { panic!("an arc") };
    assert!((circle.r - 30.0).abs() < 1e-6 && (start - 20.0).abs() < 1e-6 && (sweep - 100.0).abs() < 1e-6);
    let back = f.path().pts;
    assert!((back[0][0] - pts[0][0]).abs() < 1e-9 && (back[back.len() - 1][1] - pts[12][1]).abs() < 1e-9);
}

/// The person's case: straight sides and rounded corners that came as little lines.
#[test]
fn rounded_corners_become_arcs_and_straight_sides_stay_straight() {
    for (r, sides) in [(10.0, 4), (10.0, 6), (10.0, 40), (3.0, 8), (1.0, 30)] {
        let f = fitted(&Path::closed(plate(r, sides)), how(FitKind::Arcs));
        // Two ends to each rounding, and a point in its middle.
        assert_eq!(f.anchors.len(), 12, "radius {r}, {sides} sides");
        assert!(f.anchors.iter().all(|a| a.smooth), "no corner left");
        assert_smooth(&f);
        assert!(gap(&f.path(), &Path::closed(plate(r, 2000))) < 0.005, "radius {r}, {sides} sides");
        // Its four sides are straight, from where one rounding ends to where the next starts.
        let straight = f.anchors.iter().filter(|a| a.on == a.at).count();
        assert_eq!(straight, 4);
    }
}

#[test]
fn sharp_corners_stay_where_they_are() {
    for sides in [5, 10, 40] {
        let f = fitted(&Path::closed(bracket(sides)), how(FitKind::Arcs));
        let kept = corners(&f);
        assert_eq!(kept.len(), 5, "{kept:?}");
        for c in [[0.0, 0.0], [80.0, 0.0], [0.0, 60.0], [52.0, 60.0], [28.0, 60.0]] {
            assert!(kept.iter().any(|k| (k[0] - c[0]).hypot(k[1] - c[1]) < 1e-9), "{c:?} in {kept:?}");
        }
        assert!(gap(&f.path(), &Path::closed(bracket(3000))) < 0.005);
        assert_smooth(&f);
    }
}

#[test]
fn a_rough_outline_comes_out_clean() {
    for (clean, most) in [(plate(10.0, 40), 14), (bracket(40), 14)] {
        let f = fitted(&Path::closed(rough(&clean, 0.015)), how(FitKind::Arcs));
        assert!(f.anchors.len() <= most, "{} points", f.anchors.len());
        assert!(gap(&f.path(), &Path::closed(clean)) < TOL);
        assert_smooth(&f);
    }
}

/// A circle passes through any three points: shapes with few points must not be rounded for that.
#[test]
fn shapes_drawn_with_straight_sides_are_left_alone() {
    let polygon = |n: usize| {
        let mut pts = round([0.0, 0.0], 30.0, 0.0, 360.0, n);
        pts.pop();
        pts
    };
    let chamfered = vec![[5.0, 0.0], [95.0, 0.0], [100.0, 5.0], [100.0, 55.0], [95.0, 60.0], [5.0, 60.0], [0.0, 55.0], [0.0, 5.0]];
    let flat_chamfer = vec![[0.0, 0.0], [100.0, 0.0], [110.0, 3.0], [200.0, 60.0], [200.0, 100.0], [0.0, 100.0]];
    let bent_side = vec![[0.0, 0.0], [50.0, -5.0], [100.0, 0.0], [100.0, 40.0], [0.0, 40.0]];
    for pts in [polygon(5), polygon(6), polygon(8), polygon(12), chamfered, flat_chamfer, bent_side] {
        for kind in [FitKind::Arcs, FitKind::Bezier, FitKind::Lines] {
            let f = fitted(&Path::closed(pts.clone()), how(kind));
            assert_eq!(f.anchors.len(), pts.len(), "{kind:?}: {pts:?}");
            assert!(f.anchors.iter().all(|a| a.back == a.at && a.on == a.at), "{kind:?}: still straight");
            assert!(gap(&f.path(), &Path::closed(pts.clone())) < 1e-9);
        }
    }
}

#[test]
fn curves_that_are_no_circles_stay_within_the_tolerance() {
    let ellipse = |n: usize| {
        (0..n)
            .map(|i| {
                let a = std::f64::consts::TAU * i as f64 / n as f64;
                [60.0 * a.cos(), 35.0 * a.sin()]
            })
            .collect::<Vec<P>>()
    };
    let wave = |n: usize| {
        (0..=n)
            .map(|i| {
                let t = i as f64 / n as f64;
                [100.0 * t, 15.0 * (6.3 * t).sin() + 4.0 * (15.7 * t).sin()]
            })
            .collect::<Vec<P>>()
    };
    for kind in [FitKind::Arcs, FitKind::Bezier] {
        for n in [100, 400] {
            for (path, truth) in [(Path::closed(ellipse(n)), Path::closed(ellipse(5000))), (Path::open(wave(n)), Path::open(wave(5000)))] {
                let f = fitted(&path, how(kind));
                assert!(f.anchors.len() < 30, "{kind:?} {n}: {} points", f.anchors.len());
                assert!(gap(&f.path(), &truth) < TOL * 1.2, "{kind:?} {n}: {}", gap(&f.path(), &truth));
                assert_eq!(corners(&f).len(), if path.closed { 0 } else { 2 }, "{kind:?} {n}");
                assert_smooth(&f);
            }
        }
    }
}

/// Whatever is asked, the result passes by every point of the shape.
#[test]
fn nothing_strays_from_the_points() {
    let mut seed = 99u64;
    let mut next = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as f64 / (1u64 << 31) as f64
    };
    for case in 0..150 {
        let count = 3 + (next() * 60.0) as usize;
        let mut at = [0.0, 0.0];
        let mut way = 0.0;
        let pts: Vec<P> = (0..count)
            .map(|_| {
                way += (next() - 0.5) * if case % 3 == 0 { 0.4 } else { 2.5 };
                let step = if case % 2 == 0 { 3.0 } else { 0.05 + 8.0 * next() };
                at = [at[0] + step * f64::cos(way), at[1] + step * f64::sin(way)];
                at
            })
            .collect();
        for closed in [false, true] {
            let path = Path { pts: pts.clone(), closed };
            for kind in [FitKind::Arcs, FitKind::Bezier, FitKind::Lines] {
                for corner in [None, Some(25.0)] {
                    let f = fitted(&path, FitHow { kind, tol: TOL, corner });
                    let line = f.path();
                    let stray = path
                        .pts
                        .iter()
                        .map(|p| line.segments().map(|s| lines::distance_to_segment(*p, s.0, s.1)).fold(f64::MAX, f64::min))
                        .fold(0.0, f64::max);
                    assert!(stray <= TOL * 1.01, "case {case} {closed} {kind:?} {corner:?}: {stray}");
                    let bulge = gap(&line, &path);
                    assert!(bulge <= TOL * pieces::MOST_BULGE * 1.05, "case {case} {closed} {kind:?} {corner:?}: {bulge}");
                    assert_eq!(f.closed, closed);
                }
            }
        }
    }
}

#[test]
fn odd_shapes_come_back_as_they_were() {
    for pts in
        [vec![], vec![[1.0, 1.0]], vec![[0.0, 0.0], [1.0, 0.0]], vec![[2.0, 2.0]; 9], vec![[0.0, 0.0], [5.0, 0.0], [0.0, 0.0], [5.0, 0.0]]]
    {
        for closed in [false, true] {
            for kind in [FitKind::Arcs, FitKind::Bezier, FitKind::Lines] {
                let f = fitted(&Path { pts: pts.clone(), closed }, how(kind));
                assert!(f.path().pts.iter().all(|p| p[0].is_finite() && p[1].is_finite()));
            }
        }
    }
}

#[test]
fn part_of_a_line_becomes_an_arc_and_the_rest_stays() {
    let anchors: Vec<Anchor> = plate(10.0, 6).into_iter().map(Anchor::corner).collect();
    // The second rounded corner: points 7 to 13.
    let (new, r, strayed) = arc_part(&anchors, true, 7, 13, TOL).unwrap();
    assert!((r - 10.0).abs() < 1e-6 && strayed < 1e-6, "{r} {strayed}");
    assert_eq!(new.len(), 28 - 5 + 1, "its inner points gone, one for the arc");
    for k in (0..7).chain(14..28) {
        assert!(new.contains(&anchors[k]), "point {k} untouched");
    }
    assert!((new[7].at, new[7].back) == (anchors[7].at, anchors[7].at) && new[7].smooth, "meets the side smoothly");
    // The last rounding.
    let (new, _, strayed) = arc_part(&anchors, true, 21, 27, TOL).unwrap();
    assert!(strayed < 1e-6 && new.len() == 24);
    // From the last rounding on to the first, past the start of the loop.
    let (new, _) = smooth_part(&anchors, true, 21, 6, how(FitKind::Arcs));
    let drawn = Path::closed(sample(&new, true));
    assert!(gap(&drawn, &Path::closed(plate(10.0, 6))) < 0.1, "{}", gap(&drawn, &Path::closed(plate(10.0, 6))));
    assert_eq!(new.iter().filter(|a| anchors[7..21].contains(a)).count(), 14, "what is between stays");
    // Points in line make no arc.
    let line: Vec<Anchor> = (0..4).map(|k| Anchor::corner([k as f64, 0.0])).collect();
    assert!(arc_part(&line, false, 0, 3, TOL).is_none());
}

#[test]
fn part_of_a_line_is_smoothed_and_meets_the_rest_smoothly() {
    // A side, a wavy stretch that leaves it along the same way, a side.
    let mut pts = vec![[-30.0, 0.0]];
    pts.extend((0..=40).map(|k| [k as f64, 5.0 * (1.0 - (k as f64 / 40.0 * std::f64::consts::TAU).cos())]));
    pts.push([70.0, 0.0]);
    let anchors: Vec<Anchor> = pts.iter().map(|p| Anchor::corner(*p)).collect();
    let (new, strayed) = smooth_part(&anchors, false, 1, 41, how(FitKind::Bezier));
    assert!(new.len() < 12 && strayed < 0.1, "{} points, {strayed}", new.len());
    assert_eq!((new[0], new[new.len() - 1]), (anchors[0], anchors[42]));
    assert!(new[1].smooth && new[new.len() - 2].smooth);
    assert!((new[1].on[1]).abs() < 1e-9, "leaves along the side: {:?}", new[1]);
}
