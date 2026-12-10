//! Loops of points for a board: circles, the band a pen leaves, arcs, turned the right way and put together.

use crate::geom::{signed_area, P};
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;
use std::f64::consts::{PI, TAU};

/// Points round a circle, close enough to it.
pub(super) fn round(c: P, r: f64, tol: f64) -> Vec<P> {
    // An even count, so the circle is as wide as it is tall.
    let n = steps(r, TAU, tol).max(12).next_multiple_of(4);
    (0..n)
        .map(|k| {
            let a = TAU * k as f64 / n as f64;
            [c[0] + r * a.cos(), c[1] + r * a.sin()]
        })
        .collect()
}

/// How many straight pieces a turn of `sweep` at radius `r` needs.
fn steps(r: f64, sweep: f64, tol: f64) -> usize {
    if r <= tol {
        return 4;
    }
    let step = 2.0 * (1.0 - tol / r).clamp(-1.0, 1.0).acos();
    ((sweep.abs() / step.max(1e-3)).ceil() as usize).clamp(2, 256)
}

/// The band a round tool or pen of `width` leaves from `a` to `b`, anticlockwise.
pub(super) fn stadium(a: P, b: P, width: f64, tol: f64) -> Vec<P> {
    let r = width / 2.0;
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    if dx.hypot(dy) < crate::geom::SAME {
        return round(a, r, tol);
    }
    let t = dy.atan2(dx);
    let n = steps(r, PI, tol).max(6);
    let mut out = Vec::with_capacity(2 * n + 2);
    for (c, from) in [(b, t - PI / 2.0), (a, t + PI / 2.0)] {
        for k in 0..=n {
            let ang = from + PI * k as f64 / n as f64;
            out.push([c[0] + r * ang.cos(), c[1] + r * ang.sin()]);
        }
    }
    out
}

/// Points along an arc from `from` to `to` round `centre` (clockwise or not), without `from`.
pub(super) fn arc_points(from: P, to: P, centre: P, clockwise: bool, tol: f64) -> Vec<P> {
    let r = (from[0] - centre[0]).hypot(from[1] - centre[1]);
    let a0 = (from[1] - centre[1]).atan2(from[0] - centre[0]);
    let a1 = (to[1] - centre[1]).atan2(to[0] - centre[0]);
    let mut sweep = a1 - a0;
    if clockwise {
        while sweep >= -1e-9 {
            sweep -= TAU;
        }
        if (from[0] - to[0]).hypot(from[1] - to[1]) > crate::geom::SAME && sweep < -TAU + crate::geom::SAME {
            sweep += TAU;
        }
    } else {
        while sweep <= crate::geom::SAME {
            sweep += TAU;
        }
        if (from[0] - to[0]).hypot(from[1] - to[1]) > crate::geom::SAME && sweep > TAU - crate::geom::SAME {
            sweep -= TAU;
        }
    }
    let n = steps(r, sweep, tol);
    let mut pts: Vec<P> = (1..n)
        .map(|k| {
            let a = a0 + sweep * k as f64 / n as f64;
            [centre[0] + r * a.cos(), centre[1] + r * a.sin()]
        })
        .collect();
    pts.push(to);
    pts
}

/// Loops turned the right way for filling non-zero: outlines anticlockwise, holes clockwise.
fn turned(shapes: Vec<Vec<Vec<P>>>) -> Vec<Vec<P>> {
    let mut out = Vec::new();
    for shape in shapes {
        for (k, mut l) in shape.into_iter().enumerate() {
            if l.len() < 3 {
                continue;
            }
            if (signed_area(&l) > 0.0) != (k == 0) {
                l.reverse();
            }
            out.push(l);
        }
    }
    out
}

pub(super) fn anticlockwise(mut l: Vec<P>) -> Vec<P> {
    if signed_area(&l) < 0.0 {
        l.reverse();
    }
    l
}

/// Everything `add` covers put together with what `acc` covers (or taken away from it).
pub(super) fn combine(acc: &[Vec<P>], add: &[Vec<P>], rule: OverlayRule) -> Vec<Vec<P>> {
    // A damaged file's impossible numbers would upset the overlay: those loops are left out.
    let add: Vec<Vec<P>> = add.iter().filter(|l| crate::geom::sane(l)).cloned().collect();
    let add = &add[..];
    if add.is_empty() {
        return acc.to_vec();
    }
    if acc.is_empty() && rule == OverlayRule::Difference {
        return Vec::new();
    }
    let (subject, clip): (Vec<Vec<P>>, Vec<Vec<P>>) =
        if rule == OverlayRule::Union { (acc.iter().chain(add).cloned().collect(), Vec::new()) } else { (acc.to_vec(), add.to_vec()) };
    let rule = if rule == OverlayRule::Union { OverlayRule::Subject } else { rule };
    turned(subject.overlay(&clip, rule, FillRule::NonZero))
}
