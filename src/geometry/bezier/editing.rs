//! What the node tool does to a curve: anchors and handles moved, made smooth or sharp, added, removed, pieces shifted and bent.

use super::fitting::{chord_params, generate, newton};
use super::sampling::at;
use super::vectors::{add, len, mul, sub, unit};
use super::{Anchor, Kind};
use crate::geometry::geom::P;

/// Moves part of an anchor to `to`: the anchor itself (its handles with it), or one handle. A smooth
/// anchor's other handle turns to stay in line (keeping its length), unless `free` (Alt) breaks it
/// into a corner.
pub fn drag(a: &mut Anchor, part: u8, to: P, free: bool) {
    match part {
        0 => {
            let d = sub(to, a.at);
            a.at = to;
            a.back = add(a.back, d);
            a.on = add(a.on, d);
        }
        _ => {
            // Its handle taken in hand, it no longer sets them itself.
            a.smart = false;
            if free {
                a.smooth = false;
            }
            let (moved, other) = if part == 1 { (&mut a.back, &mut a.on) } else { (&mut a.on, &mut a.back) };
            *moved = to;
            if a.smooth {
                let keep = len(sub(*other, a.at));
                let away = unit(sub(a.at, to));
                if keep > crate::geometry::geom::NIL && len(away) > 0.5 {
                    *other = add(a.at, mul(away, keep));
                }
            }
        }
    }
}

/// Makes anchor `k` smooth (its handles brought in line, given some when it had none) or a corner.
pub fn toggle_smooth(anchors: &mut [Anchor], closed: bool, k: usize) {
    let n = anchors.len();
    if k >= n {
        return;
    }
    if anchors[k].smooth {
        anchors[k].smooth = false;
        anchors[k].smart = false;
        return;
    }
    let prev = if k > 0 {
        Some(anchors[k - 1].at)
    } else if closed {
        Some(anchors[n - 1].at)
    } else {
        None
    };
    let next = if k + 1 < n {
        Some(anchors[k + 1].at)
    } else if closed {
        Some(anchors[0].at)
    } else {
        None
    };
    let a = &mut anchors[k];
    let dir = match (prev, next) {
        (Some(p), Some(q)) => unit(sub(q, p)),
        (None, Some(q)) => unit(sub(q, a.at)),
        (Some(p), None) => unit(sub(a.at, p)),
        (None, None) => return,
    };
    let back_len = prev.map_or(0.0, |p| len(sub(a.at, p)) / 3.0).max(len(sub(a.back, a.at)).min(f64::MAX));
    let on_len = next.map_or(0.0, |q| len(sub(q, a.at)) / 3.0).max(len(sub(a.on, a.at)).min(f64::MAX));
    if prev.is_some() {
        a.back = sub(a.at, mul(dir, back_len));
    }
    if next.is_some() {
        a.on = add(a.at, mul(dir, on_len));
    }
    a.smooth = true;
}

/// Makes anchor `k` a point of this kind. Sharp pulls its handles in, so the line meets it straight
/// from both sides; smooth puts them in line; smart sets them from its neighbours.
pub fn set_kind(anchors: &mut [Anchor], closed: bool, k: usize, kind: Kind) {
    if k >= anchors.len() {
        return;
    }
    match kind {
        Kind::Sharp => {
            let a = &mut anchors[k];
            (a.back, a.on, a.smooth, a.smart) = (a.at, a.at, false, false);
        }
        Kind::Smooth => {
            if !anchors[k].smooth {
                toggle_smooth(anchors, closed, k);
            }
            anchors[k].smart = false;
        }
        Kind::Smart => {
            anchors[k].smart = true;
            anchors[k].smooth = true;
            refresh_smart(anchors, closed);
        }
    }
}

/// Sets the handles of every smart anchor from where its neighbours are now: along the line from
/// the one before to the one after, a third of the way to each.
pub fn refresh_smart(anchors: &mut [Anchor], closed: bool) {
    for k in 0..anchors.len() {
        if !anchors[k].smart {
            continue;
        }
        let (prev, next) = neighbours(anchors, closed, k);
        let a = &mut anchors[k];
        let dir = match (prev, next) {
            (Some(p), Some(q)) => unit(sub(q, p)),
            (None, Some(q)) => unit(sub(q, a.at)),
            (Some(p), None) => unit(sub(a.at, p)),
            (None, None) => continue,
        };
        a.back = prev.map_or(a.at, |p| sub(a.at, mul(dir, len(sub(a.at, p)) / 3.0)));
        a.on = next.map_or(a.at, |q| add(a.at, mul(dir, len(sub(q, a.at)) / 3.0)));
        a.smooth = true;
    }
}

/// The anchors before and after anchor `k`, if any.
fn neighbours(anchors: &[Anchor], closed: bool, k: usize) -> (Option<P>, Option<P>) {
    let n = anchors.len();
    let prev = if k > 0 {
        Some(anchors[k - 1].at)
    } else if closed && n > 1 {
        Some(anchors[n - 1].at)
    } else {
        None
    };
    let next = if k + 1 < n {
        Some(anchors[k + 1].at)
    } else if closed && n > 1 {
        Some(anchors[0].at)
    } else {
        None
    };
    (prev, next)
}

/// The point of the curve nearest `p`: (piece, how far along it 0..1, the point, the distance).
pub fn nearest(anchors: &[Anchor], closed: bool, p: P) -> Option<(usize, f64, P, f64)> {
    let n = anchors.len();
    if n < 2 {
        return None;
    }
    let pieces = if closed { n } else { n - 1 };
    let mut best: Option<(usize, f64, P, f64)> = None;
    for i in 0..pieces {
        let (a, b) = (anchors[i], anchors[(i + 1) % n]);
        let point = |t: f64| at(a.at, a.on, b.back, b.at, t);
        // Coarse steps, then a finer look around the best of them.
        let mut t_best = 0.0;
        let mut d_best = f64::MAX;
        for k in 0..=64 {
            let t = k as f64 / 64.0;
            let d = len(sub(point(t), p));
            if d < d_best {
                (t_best, d_best) = (t, d);
            }
        }
        let mut step = 1.0 / 64.0;
        for _ in 0..20 {
            step /= 2.0;
            for t in [t_best - step, t_best + step] {
                let t = t.clamp(0.0, 1.0);
                let d = len(sub(point(t), p));
                if d < d_best {
                    (t_best, d_best) = (t, d);
                }
            }
        }
        if best.is_none_or(|b| d_best < b.3) {
            best = Some((i, t_best, point(t_best), d_best));
        }
    }
    best
}

/// Puts a new anchor on piece `i` at `t` along it: the curve keeps its shape exactly (the piece is
/// split in two, de Casteljau's way). The new anchor's place in the list.
pub fn insert(anchors: &mut Vec<Anchor>, closed: bool, i: usize, t: f64) -> Option<usize> {
    let n = anchors.len();
    let pieces = if closed { n } else { n.saturating_sub(1) };
    if i >= pieces || !(0.0..=1.0).contains(&t) {
        return None;
    }
    let j = (i + 1) % n;
    let (p0, p1, p2, p3) = (anchors[i].at, anchors[i].on, anchors[j].back, anchors[j].at);
    let lerp = |a: P, b: P| add(a, mul(sub(b, a), t));
    let (q0, q1, q2) = (lerp(p0, p1), lerp(p1, p2), lerp(p2, p3));
    let (r0, r1) = (lerp(q0, q1), lerp(q1, q2));
    let s = lerp(r0, r1);
    anchors[i].on = q0;
    anchors[j].back = q2;
    // A straight piece stays straight: its new point is a corner with no handles.
    let straight = len(sub(p1, p0)) < crate::geometry::geom::NIL && len(sub(p2, p3)) < crate::geometry::geom::NIL;
    let new = if straight { Anchor::corner(s) } else { Anchor { at: s, back: r0, on: r1, smooth: true, smart: false } };
    anchors.insert(i + 1, new);
    Some(i + 1)
}

/// Takes anchor `k` away; the two pieces beside it become one, fitted to stay close to them, its
/// neighbours' handles keeping their directions. False when the curve would be too short.
pub fn remove(anchors: &mut Vec<Anchor>, closed: bool, k: usize) -> bool {
    let n = anchors.len();
    if k >= n || n <= if closed { 3 } else { 2 } {
        return false;
    }
    let has_prev = closed || k > 0;
    let has_next = closed || k + 1 < n;
    if !(has_prev && has_next) {
        // An end of an open line: the next point becomes the end.
        anchors.remove(k);
        if k == 0 {
            let a = &mut anchors[0];
            a.back = a.at;
            a.smooth = false;
        } else {
            // There were more than two anchors before this one went, so some are left.
            let a = anchors.last_mut().unwrap();
            a.on = a.at;
            a.smooth = false;
        }
        return true;
    }
    let (pi, ni) = ((k + n - 1) % n, (k + 1) % n);
    let (pa, ka, na) = (anchors[pi], anchors[k], anchors[ni]);
    // Points along the two pieces, to fit one in their place.
    let mut d: Vec<P> = (0..=24).map(|s| at(pa.at, pa.on, ka.back, ka.at, s as f64 / 24.0)).collect();
    d.extend((1..=24).map(|s| at(ka.at, ka.on, na.back, na.at, s as f64 / 24.0)));
    let t1 = if len(sub(pa.on, pa.at)) > crate::geometry::geom::NIL { unit(sub(pa.on, pa.at)) } else { unit(sub(d[1], d[0])) };
    let t2 = if len(sub(na.back, na.at)) > crate::geometry::geom::NIL {
        unit(sub(na.back, na.at))
    } else {
        unit(sub(d[d.len() - 2], d[d.len() - 1]))
    };
    let mut u = chord_params(&d);
    let mut piece = generate(&d, &u, t1, t2);
    // Each point's place along the new piece found again, a few times, for a closer fit.
    for _ in 0..12 {
        u = d.iter().zip(&u).map(|(q, &t)| newton(&piece, *q, t)).collect();
        piece = generate(&d, &u, t1, t2);
    }
    anchors[pi].on = piece[1];
    anchors[ni].back = piece[2];
    anchors.remove(k);
    true
}

/// Moves piece `i` whole: the anchors at its two ends go by `d`, their handles with them.
pub fn shift_piece(anchors: &mut [Anchor], closed: bool, i: usize, d: P) {
    let j = (i + 1) % anchors.len().max(1);
    for k in [i, j] {
        if let Some(a) = anchors.get_mut(k) {
            let to = add(a.at, d);
            drag(a, 0, to, false);
        }
    }
    refresh_smart(anchors, closed);
}

/// Bends piece `i` so the point `t` along it goes by `d`, its two ends staying where they are.
pub fn bend_piece(anchors: &mut [Anchor], closed: bool, i: usize, t: f64, d: P) {
    let n = anchors.len();
    if i >= n || n < 2 {
        return;
    }
    let j = (i + 1) % n;
    // Both handles move alike; together they weigh 3t(1-t) at that point.
    let t = t.clamp(0.1, 0.9);
    let pull = mul(d, 1.0 / (3.0 * t * (1.0 - t)));
    let (on, back) = (add(anchors[i].on, pull), add(anchors[j].back, pull));
    drag(&mut anchors[i], 2, on, false);
    drag(&mut anchors[j], 1, back, false);
    refresh_smart(anchors, closed);
}
