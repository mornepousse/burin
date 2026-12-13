//! A rounded corner found by its shape: points along a line that lie on one circle, between two
//! sides. However the line was made (drawn, rounded, read from a file) and however it was moved,
//! turned or resized since, the corner it rounds can be put back sharp.

use super::{circle_through, dist2_seg, P};

/// The most a point of a rounded corner may be off its circle, as a share of the radius.
const OFF_THE_CIRCLE: f64 = 0.02;
/// The most a line may turn at one point of a rounded corner, in degrees: more is a sharp corner.
const MOST_TURN_AT_A_POINT: f64 = 40.0;
/// The least and the most a rounded corner turns in all, in degrees.
const LEAST_TURN: f64 = 15.0;
const MOST_TURN: f64 = 170.0;
/// The fewest points that make a rounded corner: three pieces of line.
const FEWEST_POINTS: usize = 4;
/// How many times longer than its shortest piece a rounded corner's longest piece may be: arcs are
/// cut into even pieces, and a long side next to a small arc is not part of it.
const MOST_UNEVEN: f64 = 4.0;

/// A rounded corner of a line: its points from `first`, `count` of them (going on past the last
/// point to the first on a closed line), the sharp corner it rounds, and its radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoundedCorner {
    first: usize,
    count: usize,
    corner: P,
    radius: f64,
}

impl RoundedCorner {
    /// The rounded corner of a line under `at`, within `reach`: the nearest piece of line that is
    /// part of one. None when the pieces there are straight, or meet at a sharp corner.
    pub fn under(pts: &[P], closed: bool, at: P, reach: f64) -> Option<RoundedCorner> {
        let n = pts.len();
        let pieces = if closed { n } else { n.saturating_sub(1) };
        let mut near: Vec<(f64, usize)> =
            (0..pieces).map(|j| (dist2_seg(at, pts[j], pts[(j + 1) % n]).sqrt(), j)).filter(|(d, _)| *d <= reach).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.into_iter().find_map(|(_, j)| Self::around(pts, closed, j))
    }

    /// The sharp corner it rounds.
    pub fn corner(&self) -> P {
        self.corner
    }

    /// The radius it is rounded by.
    pub fn radius(&self) -> f64 {
        self.radius
    }

    /// Its points, in order along the line.
    pub fn points(&self, pts: &[P]) -> Vec<P> {
        (0..self.count).map(|k| pts[(self.first + k) % pts.len()]).collect()
    }

    /// The line with this corner sharp again: its rounded points replaced by the corner.
    pub fn sharpened(&self, pts: &[P]) -> Vec<P> {
        let n = pts.len();
        let mut out = pts.to_vec();
        // Taken from the start of the line, so a rounded corner across its first point goes too.
        out.rotate_left(self.first);
        out.splice(0..self.count, [self.corner]);
        // Then turned back, so the line starts where it did when its first point stays.
        let back = if self.first + self.count <= n { self.first } else { 0 };
        let len = out.len();
        out.rotate_right(back.min(len));
        out
    }

    /// The rounded corner that piece `j` (from point `j` to the next) is part of, grown along the
    /// line both ways for as long as its points stay on one circle.
    fn around(pts: &[P], closed: bool, j: usize) -> Option<RoundedCorner> {
        let n = pts.len();
        // A rounded corner needs a side before and after it.
        let longest = if closed { n.checked_sub(2)? } else { n };
        let (mut first, mut count) = (j, 2);
        loop {
            let mut grown = false;
            let can_go_back = closed || first > 0;
            if can_go_back && count < longest && on_one_circle(pts, (first + n - 1) % n, count + 1) {
                first = (first + n - 1) % n;
                count += 1;
                grown = true;
            }
            let can_go_on = closed || first + count < n;
            if can_go_on && count < longest && on_one_circle(pts, first, count + 1) {
                count += 1;
                grown = true;
            }
            if !grown {
                break;
            }
        }
        if count < FEWEST_POINTS || !closed && (first == 0 || first + count >= n) {
            return None;
        }
        let turned = total_turn(pts, first, count).abs().to_degrees();
        if !(LEAST_TURN..=MOST_TURN).contains(&turned) {
            return None;
        }
        let last = (first + count - 1) % n;
        let (before, after) = (pts[(first + n - 1) % n], pts[(last + 1) % n]);
        // It meets its sides smoothly: a sharp turn where it starts or ends is a corner of its own.
        let most = MOST_TURN_AT_A_POINT.to_radians();
        if turn(before, pts[first], pts[(first + 1) % n]).abs() >= most || turn(pts[(last + n - 1) % n], pts[last], after).abs() >= most {
            return None;
        }
        let corner = sides_meet(before, pts[first], pts[last], after)?;
        let radius = circle_through(pts[first], pts[(first + count / 2) % n], pts[last])?.r;
        Some(RoundedCorner { first, count, corner, radius })
    }
}

/// Whether the `count` points from `first` lie on one circle and turn one way, a little at each.
fn on_one_circle(pts: &[P], first: usize, count: usize) -> bool {
    let n = pts.len();
    let at = |k: usize| pts[(first + k) % n];
    let lengths: Vec<f64> = (1..count).map(|k| (at(k)[0] - at(k - 1)[0]).hypot(at(k)[1] - at(k - 1)[1])).collect();
    let (shortest, longest) = lengths.iter().fold((f64::MAX, 0.0f64), |(s, l), d| (s.min(*d), l.max(*d)));
    if longest > MOST_UNEVEN * shortest {
        return false;
    }
    let Some(circle) = circle_through(at(0), at(count / 2), at(count - 1)) else { return false };
    let within = OFF_THE_CIRCLE * circle.r;
    if (0..count).any(|k| ((at(k)[0] - circle.c[0]).hypot(at(k)[1] - circle.c[1]) - circle.r).abs() > within) {
        return false;
    }
    let turns: Vec<f64> = (1..count - 1).map(|k| turn(at(k - 1), at(k), at(k + 1))).collect();
    let most = MOST_TURN_AT_A_POINT.to_radians();
    let one_way = turns.iter().all(|t| *t > 0.0) || turns.iter().all(|t| *t < 0.0);
    one_way && turns.iter().all(|t| t.abs() < most)
}

/// How much the line turns from `a` through `b` to `c`, in radians, left positive.
fn turn(a: P, b: P, c: P) -> f64 {
    let (u, w) = ([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]);
    (u[0] * w[1] - u[1] * w[0]).atan2(u[0] * w[0] + u[1] * w[1])
}

/// How much the line turns in all from the side before the `count` points from `first` to the
/// side after them, in radians.
fn total_turn(pts: &[P], first: usize, count: usize) -> f64 {
    let n = pts.len();
    (0..count).map(|k| turn(pts[(first + k + n - 1) % n], pts[(first + k) % n], pts[(first + k + 1) % n])).sum()
}

/// Where the side from `a` to `b`, carried on past `b`, meets the side from `c` to `d`, carried
/// back before `c`. None when they are parallel.
fn sides_meet(a: P, b: P, c: P, d: P) -> Option<P> {
    let (u, w) = ([b[0] - a[0], b[1] - a[1]], [d[0] - c[0], d[1] - c[1]]);
    let cross = u[0] * w[1] - u[1] * w[0];
    if cross.abs() < 1e-12 * (u[0].hypot(u[1]) * w[0].hypot(w[1])).max(1e-300) {
        return None;
    }
    let t = ((c[0] - b[0]) * w[1] - (c[1] - b[1]) * w[0]) / cross;
    Some([b[0] + u[0] * t, b[1] + u[1] * t])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{corner_points, FilletKind};

    /// A 10 by 10 square from the origin, its corner at (10, 10) rounded by `r` in `pieces`.
    fn square_rounded(r: f64, pieces: usize) -> Vec<P> {
        let mut pts = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0 - r]];
        for k in 1..pieces {
            let a = (k as f64 / pieces as f64) * std::f64::consts::FRAC_PI_2;
            pts.push([10.0 - r + r * a.cos(), 10.0 - r + r * a.sin()]);
        }
        pts.extend([[10.0 - r, 10.0], [0.0, 10.0]]);
        pts
    }

    fn near(a: P, b: P) -> bool {
        (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-6
    }

    #[test]
    fn a_rounded_corner_from_a_file_is_found_and_put_back_sharp() {
        let pts = square_rounded(2.0, 8);
        let rc = RoundedCorner::under(&pts, true, [9.5, 9.5], 0.3).expect("the rounded corner");
        assert!(near(rc.corner(), [10.0, 10.0]));
        assert!((rc.radius() - 2.0).abs() < 1e-6);
        assert_eq!(rc.sharpened(&pts), vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]]);
    }

    #[test]
    fn a_turned_and_resized_corner_is_found_too() {
        let turn = |p: P| {
            let (s, c) = 0.5f64.sin_cos();
            [3.0 * (p[0] * c - p[1] * s) + 7.0, 3.0 * (p[0] * s + p[1] * c) - 4.0]
        };
        let pts: Vec<P> = square_rounded(2.0, 12).into_iter().map(turn).collect();
        let half = std::f64::consts::FRAC_1_SQRT_2;
        let at = turn([10.0 - 2.0 + 2.0 * half, 10.0 - 2.0 + 2.0 * half]);
        let rc = RoundedCorner::under(&pts, true, at, 0.5).expect("the rounded corner");
        assert!(near(rc.corner(), turn([10.0, 10.0])));
        assert!((rc.radius() - 6.0).abs() < 1e-6);
    }

    #[test]
    fn the_corners_burin_rounds_are_found() {
        let arc = corner_points([10.0, 0.0], [10.0, 10.0], [0.0, 10.0], 3.0, FilletKind::Normal, true).expect("a fillet");
        let mut pts = vec![[0.0, 0.0], [10.0, 0.0]];
        pts.extend(arc);
        pts.push([0.0, 10.0]);
        let rc = RoundedCorner::under(&pts, true, [9.1, 9.1], 0.3).expect("the rounded corner");
        assert!(near(rc.corner(), [10.0, 10.0]));
        assert!((rc.radius() - 3.0).abs() < 1e-3);
    }

    #[test]
    fn sharp_corners_straight_sides_and_whole_circles_are_not_rounded_corners() {
        let square = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        assert_eq!(RoundedCorner::under(&square, true, [10.0, 10.0], 0.5), None);
        assert_eq!(RoundedCorner::under(&square, true, [5.0, 0.0], 0.5), None);
        // A curve that meets another at a sharp point: the point is a corner, not a rounded one.
        let mut lobe = vec![[0.0, 0.0]];
        lobe.extend((1..=8).map(|k| (k as f64 / 8.0 * std::f64::consts::PI).sin_cos()).map(|(s, c)| [5.0 - 5.0 * c, 5.0 * s]));
        lobe.push([5.0, -5.0]);
        assert_eq!(RoundedCorner::under(&lobe, true, [0.2, 0.3], 0.5), None);
        let circle: Vec<P> =
            (0..32).map(|k| (k as f64 / 32.0 * std::f64::consts::TAU).sin_cos()).map(|(s, c)| [5.0 * c, 5.0 * s]).collect();
        assert_eq!(RoundedCorner::under(&circle, true, [5.0, 0.0], 0.5), None);
    }

    #[test]
    fn an_open_line_needs_a_side_on_each_end() {
        let pts = square_rounded(2.0, 8);
        // The rounded corner at the very end of an open line has no side after it.
        let end: Vec<P> = pts[1..pts.len() - 2].to_vec();
        assert_eq!(RoundedCorner::under(&end, false, [9.5, 9.5], 0.3), None);
        let whole = RoundedCorner::under(&pts, false, [9.5, 9.5], 0.3).expect("the rounded corner");
        assert!(near(whole.corner(), [10.0, 10.0]));
    }

    #[test]
    fn a_rounded_corner_across_the_first_point_of_a_closed_line() {
        let mut pts = square_rounded(2.0, 8);
        pts.rotate_left(5);
        let rc = RoundedCorner::under(&pts, true, [9.5, 9.5], 0.3).expect("the rounded corner");
        let sharp = rc.sharpened(&pts);
        assert_eq!(sharp.len(), 4);
        assert!(sharp.iter().any(|p| near(*p, [10.0, 10.0])));
    }
}
