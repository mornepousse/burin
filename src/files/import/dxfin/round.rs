//! Circles, arcs and ellipses of a drawing, in steps as fine as their size asks for.

use crate::geometry::geom::{Path, P, SAME};
use std::f64::consts::TAU;

/// The sides of a circle, at least.
const SIDES: usize = 128;
/// An arc has a step every three degrees, at least.
const LEAST_STEPS_PER_DEGREE: f64 = 1.0 / 3.0;
/// The most steps of one curve.
const MOST_STEPS: usize = 4096;

/// How many steps of a turn of `sweep` radians at radius `r` stray no more than `sag` from it.
fn steps_within(sag: f64, r: f64, sweep: f64) -> usize {
    (sweep.abs() * (r.abs() / (8.0 * sag)).sqrt()).ceil() as usize
}

/// A whole circle: 128 sides, or more on one so wide that they would stray from it.
pub(super) fn circle(c: P, r: f64, sag: f64) -> Vec<P> {
    let n = steps_within(sag, r, TAU).max(SIDES).next_multiple_of(4).min(MOST_STEPS);
    (0..n)
        .map(|k| {
            let a = TAU * k as f64 / n as f64;
            [c[0] + r * a.cos(), c[1] + r * a.sin()]
        })
        .collect()
}

/// An arc from `start` over `sweep`, in degrees.
pub(super) fn arc(c: P, r: f64, start: f64, sweep: f64, sag: f64) -> Vec<P> {
    let least = (sweep.abs() * LEAST_STEPS_PER_DEGREE).ceil().max(4.0) as usize;
    let n = steps_within(sag, r, sweep.to_radians()).max(least).min(MOST_STEPS);
    (0..=n)
        .map(|k| {
            let a = (start + sweep * k as f64 / n as f64).to_radians();
            [c[0] + r * a.cos(), c[1] + r * a.sin()]
        })
        .collect()
}

/// An ellipse round `c`, or the part of one from `t0` to `t1`, whose half axes are `major` and `minor`.
pub(super) fn ellipse(c: P, major: P, minor: P, t0: f64, mut t1: f64, sag: f64) -> Path {
    if t1 <= t0 {
        t1 += TAU;
    }
    let whole = (t1 - t0 - TAU).abs() < SAME;
    let size = major[0].hypot(major[1]).max(SAME);
    // Steps no longer than a 200th of a turn, nor straying more than the arcs do.
    let steps = (((t1 - t0) / TAU * 200.0).ceil() as usize).max(steps_within(sag, size, t1 - t0)).clamp(8, 4000);
    let count = if whole { steps } else { steps + 1 };
    let pts: Vec<P> = (0..count)
        .map(|k| {
            let (s, t) = (t0 + (t1 - t0) * k as f64 / steps as f64).sin_cos();
            [c[0] + t * major[0] + s * minor[0], c[1] + t * major[1] + s * minor[1]]
        })
        .collect();
    if whole {
        Path::closed(pts)
    } else {
        Path::open(pts)
    }
}
