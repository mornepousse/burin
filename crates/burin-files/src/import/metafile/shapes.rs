//! The shapes a metafile names by their box: rectangles, rounded ones, ellipses and the parts of
//! them, worked out in the drawing's numbers and given in the job's, in steps no further than
//! `sag` from the curve.

use crate::import::affine::{apply, turn, Affine};
use crate::import::dxfin::round;
use burin_geometry::geom::{Path, P};
use std::f64::consts::{FRAC_PI_2, PI};

/// How the part of an ellipse is closed: not at all, through its centre, or straight across.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum ArcEnd {
    Open,
    Pie,
    Chord,
}

/// The box's centre and half sizes, whichever way round its corners are given.
fn centre_and_halves(b: [P; 2]) -> (P, P) {
    let c = [(b[0][0] + b[1][0]) / 2.0, (b[0][1] + b[1][1]) / 2.0];
    (c, [(b[1][0] - b[0][0]).abs() / 2.0, (b[1][1] - b[0][1]).abs() / 2.0])
}

/// The four corners of a box.
pub(super) fn rectangle(m: &Affine, b: [P; 2]) -> Path {
    let [a, c] = b;
    Path::closed([a, [c[0], a[1]], c, [a[0], c[1]]].map(|p| apply(m, p)).to_vec())
}

/// The ellipse that fills a box.
pub(super) fn ellipse(m: &Affine, b: [P; 2], sag: f64) -> Option<Path> {
    let (c, h) = centre_and_halves(b);
    (h[0] > 0.0 && h[1] > 0.0).then(|| round::ellipse(apply(m, c), turn(m, [h[0], 0.0]), turn(m, [0.0, h[1]]), 0.0, 0.0, sag))
}

/// A box with its corners rounded by quarters of an ellipse `corner` wide and high.
pub(super) fn round_rectangle(m: &Affine, b: [P; 2], corner: P, sag: f64) -> Path {
    let (lo, hi) = ([b[0][0].min(b[1][0]), b[0][1].min(b[1][1])], [b[0][0].max(b[1][0]), b[0][1].max(b[1][1])]);
    let half = [(corner[0].abs() / 2.0).min((hi[0] - lo[0]) / 2.0), (corner[1].abs() / 2.0).min((hi[1] - lo[1]) / 2.0)];
    if !(half[0] > 0.0 && half[1] > 0.0) {
        return rectangle(m, b);
    }
    let centres = [
        [lo[0] + half[0], lo[1] + half[1]],
        [hi[0] - half[0], lo[1] + half[1]],
        [hi[0] - half[0], hi[1] - half[1]],
        [lo[0] + half[0], hi[1] - half[1]],
    ];
    let (major, minor) = (turn(m, [half[0], 0.0]), turn(m, [0.0, half[1]]));
    let mut pts = Vec::new();
    for (k, c) in centres.iter().enumerate() {
        let from = PI + FRAC_PI_2 * k as f64;
        pts.extend(round::ellipse(apply(m, *c), major, minor, from, from + FRAC_PI_2, sag).pts);
    }
    Path::closed(pts)
}

/// The part of the ellipse filling a box from where the line from its centre to `start` meets it
/// to where the one to `end` does, the angle on the ellipse growing or not; the whole of it when
/// they meet it at the same place.
pub(super) fn arc(m: &Affine, b: [P; 2], start: P, end: P, growing: bool, how: ArcEnd, sag: f64) -> Option<Path> {
    let (c, h) = centre_and_halves(b);
    if !(h[0] > 0.0 && h[1] > 0.0) {
        return None;
    }
    let angle = |p: P| ((p[1] - c[1]) * h[0]).atan2((p[0] - c[0]) * h[1]);
    let (from, to) = if growing { (angle(start), angle(end)) } else { (angle(end), angle(start)) };
    let mut part = round::ellipse(apply(m, c), turn(m, [h[0], 0.0]), turn(m, [0.0, h[1]]), from, to, sag);
    if part.closed {
        return Some(part);
    }
    if !growing {
        part.pts.reverse();
    }
    match how {
        ArcEnd::Open => Some(part),
        ArcEnd::Pie => {
            part.pts.push(apply(m, c));
            Some(Path::closed(part.pts))
        }
        ArcEnd::Chord => Some(Path::closed(part.pts)),
    }
}

/// How many points a cubic curve is followed in.
pub(super) fn curve_steps(a: P, b: P, c: P, d: P, sag: f64) -> usize {
    burin_geometry::bezier::steps_within(a, b, c, d, sag).clamp(2, 400)
}

/// The points of a cubic curve from `a`, through its controls to `d`, `a` left out.
pub(super) fn curve(a: P, b: P, c: P, d: P, sag: f64) -> Vec<P> {
    let n = curve_steps(a, b, c, d, sag);
    (1..=n)
        .map(|k| {
            let t = k as f64 / n as f64;
            let u = 1.0 - t;
            let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
            [w[0] * a[0] + w[1] * b[0] + w[2] * c[0] + w[3] * d[0], w[0] * a[1] + w[1] * b[1] + w[2] * c[1] + w[3] * d[1]]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::import::affine::SAME_PLACE;

    #[test]
    fn a_quarter_arc_goes_the_way_it_is_asked() {
        let b = [[-10.0, -10.0], [10.0, 10.0]];
        let up = arc(&SAME_PLACE, b, [5.0, 0.0], [0.0, 5.0], true, ArcEnd::Open, 0.01).unwrap();
        assert!(!up.closed);
        let (first, last) = (up.pts[0], up.pts[up.pts.len() - 1]);
        assert!((first[0] - 10.0).abs() < 1e-9 && (last[1] - 10.0).abs() < 1e-9, "{first:?} {last:?}");
        assert!(up.pts.iter().all(|p| p[0] >= -1e-9 && p[1] >= -1e-9));
        // The other way round, three quarters of a turn.
        let down = arc(&SAME_PLACE, b, [5.0, 0.0], [0.0, 5.0], false, ArcEnd::Pie, 0.01).unwrap();
        assert!(down.closed && down.pts.iter().any(|p| p[0] < -9.0));
        assert_eq!(down.pts[down.pts.len() - 1], [0.0, 0.0]);
    }

    #[test]
    fn rounded_corners_stay_in_the_box() {
        let r = round_rectangle(&SAME_PLACE, [[0.0, 0.0], [40.0, 20.0]], [10.0, 10.0], 0.01);
        assert!(r.closed && r.pts.iter().all(|p| p[0] > -1e-9 && p[0] < 40.0 + 1e-9 && p[1] > -1e-9 && p[1] < 20.0 + 1e-9));
        assert_eq!(round_rectangle(&SAME_PLACE, [[0.0, 0.0], [40.0, 20.0]], [0.0, 0.0], 0.01).pts.len(), 4);
    }
}
