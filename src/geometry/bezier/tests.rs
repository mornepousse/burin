//! Tests of the curves.

use super::sampling::at;
use super::vectors::{add, len, sub};
use super::*;
use crate::geometry::geom::P;
use crate::geometry::geom::{NEAR, ROUNDING, SAME};

#[test]
fn two_ends_join_straight_curved_or_in_the_middle() {
    let line = |p: P, q: P| vec![Anchor::corner(p), Anchor::corner(q)];
    let (a, b) = (line([0.0, 0.0], [4.0, 0.0]), line([4.0, 2.0], [0.0, 2.0]));
    assert_eq!(sample(&join(&a, &b, Joint::Straight), false), [[0.0, 0.0], [4.0, 0.0], [4.0, 2.0], [0.0, 2.0]]);
    // The curve leaves each line the way it was going, so it bulges out beyond them.
    let round = sample(&join(&a, &b, Joint::Curved), false);
    let far = round.iter().fold(0.0f64, |m, p| m.max(p[0]));
    assert!(far > 4.4 && far < 5.0, "{far}");
    let middle = join(&a, &b, Joint::Middle);
    assert_eq!(sample(&middle, false), [[0.0, 0.0], [4.0, 1.0], [0.0, 2.0]]);
    // Closed on itself: three sides of a square make four, and the curve closes two.
    let u = join(&a, &b, Joint::Straight);
    assert_eq!(close(&u, Joint::Straight).unwrap().len(), 4);
    assert_eq!(close(&u, Joint::Middle).unwrap().len(), 3);
    assert!(close(&a, Joint::Straight).is_none(), "one straight line encloses nothing");
    assert_eq!(reversed(&reversed(&round_trip())), round_trip());
}

fn round_trip() -> Vec<Anchor> {
    through(&[[0.0, 0.0], [4.0, 4.0], [8.0, 0.0]], false)
}

#[test]
fn a_piece_moves_whole_or_bends_to_where_it_is_pulled() {
    let mut a = through(&[[0.0, 0.0], [4.0, 4.0], [8.0, 0.0]], false);
    let spot = at(a[0].at, a[0].on, a[1].back, a[1].at, 0.4);
    for k in &mut a {
        (k.smooth, k.smart) = (false, false);
    }
    bend_piece(&mut a, false, 0, 0.4, [-1.0, 0.5]);
    let now = at(a[0].at, a[0].on, a[1].back, a[1].at, 0.4);
    assert!(len(sub(now, add(spot, [-1.0, 0.5]))) < SAME, "the point pulled follows: {now:?}");
    assert_eq!((a[0].at, a[1].at), ([0.0, 0.0], [4.0, 4.0]), "its ends stay");
    shift_piece(&mut a, false, 1, [1.0, 1.0]);
    assert_eq!((a[0].at, a[1].at, a[2].at), ([0.0, 0.0], [5.0, 5.0], [9.0, 1.0]));
}

#[test]
fn a_point_added_keeps_the_shape_and_one_removed_stays_close() {
    let mut a = through(&[[0.0, 0.0], [4.0, 4.0], [8.0, 0.0]], false);
    let before = sample(&a, false);
    let (i, t, p, d) = nearest(&a, false, [2.0, 3.6]).unwrap();
    assert!(d < 1.0);
    let k = insert(&mut a, false, i, t).unwrap();
    assert_eq!(a.len(), 4);
    assert!(len(sub(a[k].at, p)) < SAME);
    // The curve hasn't moved: every old point is on the new curve.
    for q in before.iter().step_by(4) {
        assert!(nearest(&a, false, *q).unwrap().3 < NEAR, "{q:?}");
    }
    // Taken away again: back to three anchors, close to what it was.
    assert!(remove(&mut a, false, k));
    assert_eq!(a.len(), 3);
    for q in before.iter().step_by(4) {
        assert!(nearest(&a, false, *q).unwrap().3 < 0.05, "{q:?}");
    }
    // A straight line keeps straight points.
    let mut s = vec![Anchor::corner([0.0, 0.0]), Anchor::corner([10.0, 0.0])];
    insert(&mut s, false, 0, 0.3).unwrap();
    assert!(s[1].at[1].abs() < 1e-12 && !s[1].smooth && s[1].back == s[1].at && s[1].on == s[1].at, "{:?}", s[1]);
    // Not below two anchors on a line, three round a loop.
    let mut two = vec![Anchor::corner([0.0, 0.0]), Anchor::corner([1.0, 0.0])];
    assert!(!remove(&mut two, false, 0));
}

#[test]
fn a_rectangle_and_a_circle_become_curves() {
    let rect = from_points(&[[0.0, 0.0], [10.0, 0.0], [10.0, 5.0], [0.0, 5.0]], true);
    assert_eq!(rect.len(), 4);
    assert!(rect.iter().all(|a| !a.smooth));
    let circle: Vec<P> = (0..64)
        .map(|k| {
            let t = k as f64 / 64.0 * std::f64::consts::TAU;
            [10.0 * t.cos(), 10.0 * t.sin()]
        })
        .collect();
    let c = from_points(&circle, true);
    assert!(c.len() <= 8 && c.len() >= 2, "{}", c.len());
    for q in &circle {
        assert!(nearest(&c, true, *q).unwrap().3 < 0.05, "{q:?}");
    }
}

#[test]
fn the_three_kinds_of_point() {
    let mut a = through(&[[0.0, 0.0], [3.0, 3.0], [6.0, 0.0]], false);
    set_kind(&mut a, false, 1, Kind::Sharp);
    assert_eq!((a[1].back, a[1].on, a[1].kind()), ([3.0, 3.0], [3.0, 3.0], Kind::Sharp));
    set_kind(&mut a, false, 1, Kind::Smooth);
    assert_eq!(a[1].kind(), Kind::Smooth);
    assert!(len(sub(a[1].on, a[1].at)) > 0.5);
    set_kind(&mut a, false, 1, Kind::Smart);
    assert_eq!(a[1].kind(), Kind::Smart);
    // A smart point follows its neighbours: the next one moved up, its handles turn.
    a[2].at = [6.0, 6.0];
    refresh_smart(&mut a, false);
    assert!((a[1].on[1] - 4.0).abs() < SAME && (a[1].back[1] - 2.0).abs() < SAME, "{:?}", a[1]);
    // Its handle taken in hand, it is a plain smooth point again.
    drag(&mut a[1], 2, [4.0, 5.0], false);
    assert_eq!(a[1].kind(), Kind::Smooth);
}

#[test]
fn a_shaky_start_gives_no_extra_anchor_by_the_ends() {
    // A wave drawn with a shaking hand, every third point off by 0.8.
    let pts: Vec<P> =
        (0..=120).map(|i| [100.0 + i as f64 * 3.0, 200.0 + (i as f64 * 0.08).sin() * 60.0 + if i % 3 == 0 { 0.8 } else { 0.0 }]).collect();
    let anchors = fit(&pts, false, 2.7, 70.0);
    assert!(anchors.len() <= 5, "{}", anchors.len());
    for w in anchors.windows(2) {
        assert!(len(sub(w[1].at, w[0].at)) > 40.0, "anchors bunched up: {:?}", anchors.iter().map(|a| a.at).collect::<Vec<_>>());
    }
}

#[test]
fn a_hand_drawn_wave_becomes_a_few_anchors_close_to_it() {
    let pts: Vec<P> = (0..=200)
        .map(|i| {
            let x = i as f64 * 0.05;
            [x, x.sin() * 2.0 + if i % 2 == 0 { 0.01 } else { -0.01 }]
        })
        .collect();
    let anchors = fit(&pts, false, 0.05, 70.0);
    assert!(anchors.len() >= 3 && anchors.len() <= 12, "{}", anchors.len());
    assert_eq!(anchors[0].at, pts[0]);
    assert_eq!(anchors.last().unwrap().at, *pts.last().unwrap());
    let line = sample(&anchors, false);
    for p in &line {
        assert!((p[1] - p[0].sin() * 2.0).abs() < 0.12, "{p:?}");
    }
    assert!(anchors[1..anchors.len() - 1].iter().all(|a| a.smooth), "a wave has no corners");
    for a in anchors.iter().filter(|a| a.smooth) {
        let (u, w) = (sub(a.at, a.back), sub(a.on, a.at));
        assert!((u[0] * w[1] - u[1] * w[0]).abs() < ROUNDING * (len(u) * len(w)).max(1e-12), "handles in line");
    }
}

#[test]
fn corners_stay_corners_and_a_loop_closes() {
    // An L: two straight strokes meeting at a right angle.
    let mut pts: Vec<P> = (0..=50).map(|i| [0.0, 5.0 - i as f64 * 0.1]).collect();
    pts.extend((1..=50).map(|i| [i as f64 * 0.1, 0.0]));
    let anchors = fit(&pts, false, 0.02, 60.0);
    assert!(anchors.iter().any(|a| !a.smooth && len(sub(a.at, [0.0, 0.0])) < 0.05), "the corner is an anchor");
    assert!(anchors.len() <= 5, "{}", anchors.len());
    // A circle drawn round: closed, a handful of anchors.
    let ring: Vec<P> = (0..120)
        .map(|i| {
            let t = std::f64::consts::TAU * i as f64 / 120.0;
            [3.0 * t.cos(), 3.0 * t.sin()]
        })
        .collect();
    let anchors = fit(&ring, true, 0.02, 70.0);
    assert!(anchors.len() >= 3 && anchors.len() <= 10, "{}", anchors.len());
    assert!(sample(&anchors, true).iter().all(|p| (len(*p) - 3.0).abs() < 0.05));
}

#[test]
fn a_curve_through_points_passes_through_them() {
    let pts = [[0.0, 0.0], [2.0, 2.0], [4.0, 0.0], [6.0, 2.0]];
    let anchors = through(&pts, false);
    assert_eq!(anchors.len(), 4);
    let line = sample(&anchors, false);
    for p in pts {
        assert!(line.iter().any(|q| len(sub(*q, p)) < SAME));
    }
}

/// A long, gentle cubic (110 mm, bowing 2 mm) is drawn in steps that stay within
/// `geom::ARC_SAG_MM` of it.
#[test]
fn a_long_gentle_curve_is_drawn_close_to_it() {
    let (a, c1, c2, b) = ([0.0, 0.0], [36.0, 2.6], [74.0, 2.6], [110.0, 0.0]);
    let n = steps_within(a, c1, c2, b, crate::geometry::geom::ARC_SAG_MM);
    let at = |t: f64| {
        let u = 1.0 - t;
        [
            u * u * u * a[0] + 3.0 * u * u * t * c1[0] + 3.0 * u * t * t * c2[0] + t * t * t * b[0],
            u * u * u * a[1] + 3.0 * u * u * t * c1[1] + 3.0 * u * t * t * c2[1] + t * t * t * b[1],
        ]
    };
    let mut worst = 0f64;
    for i in 0..n {
        let (p, q) = (at(i as f64 / n as f64), at((i + 1) as f64 / n as f64));
        for k in 1..10 {
            let m = at((i as f64 + k as f64 / 10.0) / n as f64);
            worst = worst.max(crate::geometry::geom::dist2_seg(m, p, q).sqrt());
        }
    }
    assert!(worst <= crate::geometry::geom::ARC_SAG_MM + crate::geometry::geom::NEAR, "{n} steps stray {worst:.4}");
}
