//! Corners of a shape rounded or cleared: a fillet between two straight sides, a dog-bone, a
//! T-bone or a loop, and a rounded corner between sides that are curves.

use crate::geom::{arc_through, P};

/// How a corner is rounded or cleared.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum FilletKind {
    Normal,
    DogBone,
    TBone,
    /// A loop outside the corner: the sides run on past it and turn round a circle, so a plasma
    /// torch or a drag knife turns the corner without stopping.
    Loop,
}

/// Replaces corner `c` between `a` and `b`, or `None` when the corner can't take this radius.
/// `t_on_first`: a T-bone goes along the side from `a` rather than the one to `b`.
pub fn corner_points(a: P, c: P, b: P, r: f64, kind: FilletKind, t_on_first: bool) -> Option<Vec<P>> {
    let unit = |p: P, q: P| {
        let l = (q[0] - p[0]).hypot(q[1] - p[1]);
        (l > crate::geom::NIL).then(|| [(q[0] - p[0]) / l, (q[1] - p[1]) / l])
    };
    let (u, v) = (unit(c, a)?, unit(c, b)?);
    let cos = (u[0] * v[0] + u[1] * v[1]).clamp(-1.0, 1.0);
    let half = cos.acos() / 2.0;
    if !(0.02..=1.54).contains(&half) || r <= 0.0 {
        return None;
    }
    let (la, lb) = ((a[0] - c[0]).hypot(a[1] - c[1]), (b[0] - c[0]).hypot(b[1] - c[1]));
    let arc = |centre: P, from: P, to: P, sweep_long: bool| -> Vec<P> {
        let a0 = (from[1] - centre[1]).atan2(from[0] - centre[0]);
        let a1 = (to[1] - centre[1]).atan2(to[0] - centre[0]);
        let mut d = (a1 - a0).rem_euclid(std::f64::consts::TAU);
        let short = d <= std::f64::consts::PI;
        if short == sweep_long {
            d -= std::f64::consts::TAU;
        }
        (0..=24)
            .map(|i| {
                let t = a0 + d * i as f64 / 24.0;
                [centre[0] + r * t.cos(), centre[1] + r * t.sin()]
            })
            .collect()
    };
    match kind {
        FilletKind::Normal => {
            let reach = r / half.tan();
            if reach >= la || reach >= lb {
                return None;
            }
            let bis = unit([0.0, 0.0], [u[0] + v[0], u[1] + v[1]])?;
            let centre = [c[0] + bis[0] * r / half.sin(), c[1] + bis[1] * r / half.sin()];
            let (from, to) = ([c[0] + u[0] * reach, c[1] + u[1] * reach], [c[0] + v[0] * reach, c[1] + v[1] * reach]);
            Some(arc(centre, from, to, false))
        }
        FilletKind::DogBone | FilletKind::TBone => {
            // A round notch past the corner, so a square part seats fully. Dog-bone: a circle
            // through the corner with its centre on the bisector, the outline following it from
            // where it crosses one side to where it crosses the other. T-bone: a half circle on the
            // second side, starting at the corner.
            let (centre, from, to) = if kind == FilletKind::DogBone {
                let bis = unit([0.0, 0.0], [u[0] + v[0], u[1] + v[1]])?;
                let d = 2.0 * r * half.cos();
                if d >= la || d >= lb {
                    return None;
                }
                ([c[0] + bis[0] * r, c[1] + bis[1] * r], [c[0] + u[0] * d, c[1] + u[1] * d], [c[0] + v[0] * d, c[1] + v[1] * d])
            } else if t_on_first {
                // Along the first side: from 2r back on it, round to the corner.
                if 2.0 * r >= la {
                    return None;
                }
                ([c[0] + u[0] * r, c[1] + u[1] * r], [c[0] + u[0] * 2.0 * r, c[1] + u[1] * 2.0 * r], c)
            } else {
                if 2.0 * r >= lb {
                    return None;
                }
                ([c[0] + v[0] * r, c[1] + v[1] * r], c, [c[0] + v[0] * 2.0 * r, c[1] + v[1] * 2.0 * r])
            };
            // The arc goes round the side away from the shape: through the corner (dog-bone), or
            // away from the other side (T-bone).
            let away = if t_on_first { v } else { u };
            let through = if kind == FilletKind::DogBone { c } else { [centre[0] - away[0] * r, centre[1] - away[1] * r] };
            let mut pts = arc_through(centre, r, from, to, through);
            if kind == FilletKind::TBone && t_on_first {
                // The corner itself stays, the arc ending there.
                if let Some(last) = pts.last_mut() {
                    *last = c;
                }
            }
            Some(pts)
        }
        FilletKind::Loop => {
            // Both sides run on past the corner to where a circle outside it touches their lines,
            // and the path goes round that circle, crossing itself at the corner.
            let t = r / half.tan();
            let bis = unit([0.0, 0.0], [u[0] + v[0], u[1] + v[1]])?;
            let centre = [c[0] - bis[0] * r / half.sin(), c[1] - bis[1] * r / half.sin()];
            let (ta, tb) = ([c[0] - u[0] * t, c[1] - u[1] * t], [c[0] - v[0] * t, c[1] - v[1] * t]);
            // Round the far side of the circle, away from the corner.
            let far = [centre[0] - bis[0] * r, centre[1] - bis[1] * r];
            let mut pts = vec![c];
            pts.extend(arc_through(centre, r, ta, tb, far));
            pts.push(c);
            Some(pts)
        }
    }
}

/// A rounded corner of `radius` at point `i` of a path whose sides may be curves (many short
/// pieces): each side moved in by the radius, their crossing nearest the corner is the centre, and
/// the arc runs between the feet of the centre on the sides. The path's new points and the arc.
pub fn round_corner(pts: &[P], closed: bool, i: usize, radius: f64) -> Option<(Vec<P>, Vec<P>)> {
    let n = pts.len();
    if radius <= 0.0 || n < 3 {
        return None;
    }
    // Each side as points walking away from the corner, at most half the shape.
    let reach = if closed { n / 2 } else { n };
    let side = |step: isize| -> Vec<(usize, P)> {
        let mut out = vec![(i, pts[i])];
        for k in 1..reach as isize {
            let at = i as isize + step * k;
            if !closed && (at < 0 || at >= n as isize) {
                break;
            }
            let at = at.rem_euclid(n as isize) as usize;
            out.push((at, pts[at]));
        }
        out
    };
    let (back, fwd) = (side(-1), side(1));
    if back.len() < 2 || fwd.len() < 2 {
        return None;
    }
    let unit = |p: P, q: P| {
        let l = (q[0] - p[0]).hypot(q[1] - p[1]);
        (l > 1e-12).then(|| [(q[0] - p[0]) / l, (q[1] - p[1]) / l])
    };
    let (u, v) = (unit(back[0].1, back[1].1)?, unit(fwd[0].1, fwd[1].1)?);
    let cross = u[0] * v[1] - u[1] * v[0];
    if cross.abs() < 1e-9 {
        return None;
    }
    // Moved toward the other side: left of the way walked on one side, right on the other.
    let left = |d: P| [-d[1], d[0]];
    let moved = |chain: &[(usize, P)], sign: f64| -> Vec<(P, P)> {
        chain
            .windows(2)
            .filter_map(|w| {
                let d = unit(w[0].1, w[1].1)?;
                let m = left(d);
                Some((
                    [w[0].1[0] + sign * m[0] * radius, w[0].1[1] + sign * m[1] * radius],
                    [w[1].1[0] + sign * m[0] * radius, w[1].1[1] + sign * m[1] * radius],
                ))
            })
            .collect()
    };
    let (sa, sb) = (cross.signum(), -cross.signum());
    let (ma, mb) = (moved(&back, sa), moved(&fwd, sb));
    // The crossing of the moved sides nearest the corner (pieces of a curve moved one by one leave
    // small gaps at their joints, so each piece reaches a little past its ends).
    let mut best: Option<(usize, usize, P)> = None;
    'search: for (ja, a) in ma.iter().enumerate() {
        for (jb, b) in mb.iter().enumerate() {
            if best.is_some_and(|(x, y, _)| ja + jb >= x + y) {
                continue;
            }
            if let Some(o) = crossing_with_slack(a.0, a.1, b.0, b.1, 0.02) {
                best = Some((ja, jb, o));
                if ja == 0 && jb == 0 {
                    break 'search;
                }
            }
        }
    }
    let (ja, jb, o) = best?;
    // The feet of the centre on the two sides: where the arc meets them.
    let foot = |p: P, q: P| {
        let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
        let t = (((o[0] - p[0]) * dx + (o[1] - p[1]) * dy) / (dx * dx + dy * dy).max(1e-18)).clamp(0.0, 1.0);
        [p[0] + dx * t, p[1] + dy * t]
    };
    let ta = foot(back[ja].1, back[ja + 1].1);
    let tb = foot(fwd[jb].1, fwd[jb + 1].1);
    // The arc, the short way round.
    let a0 = (ta[1] - o[1]).atan2(ta[0] - o[0]);
    let a1 = (tb[1] - o[1]).atan2(tb[0] - o[0]);
    let mut sweep = a1 - a0;
    while sweep > std::f64::consts::PI {
        sweep -= std::f64::consts::TAU;
    }
    while sweep < -std::f64::consts::PI {
        sweep += std::f64::consts::TAU;
    }
    let steps = ((sweep.abs() / 5f64.to_radians()).ceil() as usize).max(2);
    let arc: Vec<P> = (0..=steps)
        .map(|k| {
            let t = a0 + sweep * k as f64 / steps as f64;
            [o[0] + radius * t.cos(), o[1] + radius * t.sin()]
        })
        .collect();
    // The path again: up to the arc's start on the way in, the arc, then on from its end.
    let first_dropped = back[ja + 1].0; // the last point kept before the arc
    let last_dropped = fwd[jb + 1].0; // the first point kept after it
    let mut out: Vec<P> = Vec::new();
    if closed {
        // The arc, then round from just after it to just before it; then turned so the shape
        // starts where it did (when that point is kept).
        out.extend(arc.iter().copied());
        let mut kept: Vec<usize> = Vec::new();
        let mut k = last_dropped;
        loop {
            kept.push(k);
            out.push(pts[k]);
            if k == first_dropped {
                break;
            }
            k = (k + 1) % n;
            if kept.len() > n {
                return None;
            }
        }
        if let Some(at) = kept.iter().position(|k| *k == 0) {
            out.rotate_left(arc.len() + at);
        }
    } else {
        out.extend_from_slice(&pts[..=first_dropped]);
        out.extend(arc.iter().copied());
        out.extend_from_slice(&pts[last_dropped..]);
    }
    if out.len() < 3 {
        return None;
    }
    Some((out, arc))
}

/// Where segments a-b and c-d cross, each reaching `slack` of its length past its ends.
pub fn crossing_with_slack(a: P, b: P, c: P, d: P, slack: f64) -> Option<P> {
    let r = [b[0] - a[0], b[1] - a[1]];
    let q = [d[0] - c[0], d[1] - c[1]];
    let den = r[0] * q[1] - r[1] * q[0];
    if den.abs() < 1e-15 {
        return None;
    }
    let w = [c[0] - a[0], c[1] - a[1]];
    let t = (w[0] * q[1] - w[1] * q[0]) / den;
    let u = (w[0] * r[1] - w[1] * r[0]) / den;
    let ok = |x: f64| (-slack..=1.0 + slack).contains(&x);
    (ok(t) && ok(u)).then(|| [a[0] + r[0] * t, a[1] + r[1] * t])
}
