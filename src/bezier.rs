//! Curves made of anchor points with handles (cubic Bézier curves), as drawing programs keep them:
//! each anchor has a handle back towards the previous one and a handle on towards the next. A
//! smooth anchor keeps its two handles in line; a corner lets them point anywhere. The pencil and
//! the curve tool make these, the node tool moves anchors and handles, and the shape's lines are
//! worked out from them.

use crate::geom::P;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Anchor {
    pub at: P,
    /// The handle towards the previous anchor (equal to `at` when there is none).
    pub back: P,
    /// The handle towards the next anchor.
    pub on: P,
    pub smooth: bool,
    /// Its handles are worked out from its neighbours, and follow them when they move.
    #[serde(default)]
    pub smart: bool,
}

/// What kind of point an anchor is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A corner: the line may turn there.
    Sharp,
    /// The line goes straight through: its two handles stay in line.
    Smooth,
    /// Smooth, its handles set by themselves from the points beside it.
    Smart,
}

impl Anchor {
    pub fn corner(at: P) -> Self {
        Anchor { at, back: at, on: at, smooth: false, smart: false }
    }

    pub fn moved(mut self, f: &impl Fn(P) -> P) -> Self {
        self.at = f(self.at);
        self.back = f(self.back);
        self.on = f(self.on);
        self
    }

    pub fn kind(&self) -> Kind {
        if self.smart {
            Kind::Smart
        } else if self.smooth {
            Kind::Smooth
        } else {
            Kind::Sharp
        }
    }
}

fn add(a: P, b: P) -> P {
    [a[0] + b[0], a[1] + b[1]]
}
fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1]]
}
fn mul(a: P, k: f64) -> P {
    [a[0] * k, a[1] * k]
}
fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
fn len(a: P) -> f64 {
    a[0].hypot(a[1])
}
fn unit(a: P) -> P {
    let l = len(a);
    if l > crate::geom::NIL {
        mul(a, 1.0 / l)
    } else {
        [0.0, 0.0]
    }
}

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
                if keep > crate::geom::NIL && len(away) > 0.5 {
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
    let straight = len(sub(p1, p0)) < crate::geom::NIL && len(sub(p2, p3)) < crate::geom::NIL;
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
    let t1 = if len(sub(pa.on, pa.at)) > crate::geom::NIL { unit(sub(pa.on, pa.at)) } else { unit(sub(d[1], d[0])) };
    let t2 =
        if len(sub(na.back, na.at)) > crate::geom::NIL { unit(sub(na.back, na.at)) } else { unit(sub(d[d.len() - 2], d[d.len() - 1])) };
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

/// How two ends of lines are brought together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Joint {
    /// A straight piece between them.
    Straight,
    /// A curved piece that carries on from both lines.
    Curved,
    /// Both moved to the middle between them.
    Middle,
}

/// The same line run the other way.
pub fn reversed(anchors: &[Anchor]) -> Vec<Anchor> {
    anchors.iter().rev().map(|a| Anchor { back: a.on, on: a.back, ..*a }).collect()
}

/// Joins the end of `first` to the start of `second`.
pub fn join(first: &[Anchor], second: &[Anchor], how: Joint) -> Vec<Anchor> {
    let mut out = first.to_vec();
    let mut rest = second.to_vec();
    // Where each line comes from, to carry on its way.
    let before = first.iter().rev().nth(1).map(|a| a.on);
    let after = second.get(1).map(|b| b.back);
    if let (Some(a), Some(b)) = (out.last_mut(), rest.first_mut()) {
        meet(a, b, before, after, how);
        if how == Joint::Middle {
            a.on = b.on;
            rest.remove(0);
        }
    }
    out.append(&mut rest);
    refresh_smart(&mut out, false);
    out
}

/// Closes an open line, its end joined to its start; None when nothing would be enclosed.
pub fn close(anchors: &[Anchor], how: Joint) -> Option<Vec<Anchor>> {
    let mut out = anchors.to_vec();
    if out.len() < 2 {
        return None;
    }
    let (before, after) = (out[out.len() - 2].on, out[1].back);
    let mut last = out.pop()?;
    meet(&mut last, &mut out[0], Some(before), Some(after), how);
    if how == Joint::Middle {
        out[0].back = last.back;
    } else {
        out.push(last);
    }
    refresh_smart(&mut out, true);
    let flat = out.len() < 2 || crate::geom::signed_area(&sample(&out, true)).abs() < crate::geom::SAME;
    (!flat).then_some(out)
}

/// Sets the handles (and, for the middle, the places) of two ends about to be joined: `a` ends a
/// line, `b` starts the next. `before` and `after` are what the lines head from and to beyond them.
fn meet(a: &mut Anchor, b: &mut Anchor, before: Option<P>, after: Option<P>, how: Joint) {
    (a.smart, b.smart) = (false, false);
    (a.smooth, b.smooth) = (false, false);
    match how {
        Joint::Straight => (a.on, b.back) = (a.at, b.at),
        Joint::Curved => {
            // Out of each line the way it was going.
            let reach = len(sub(b.at, a.at)) * 0.4;
            let way = |end: P, handle: P, from: Option<P>| {
                let own = sub(end, handle);
                if len(own) > crate::geom::SAME {
                    unit(own)
                } else {
                    from.map_or([0.0, 0.0], |f| unit(sub(end, f)))
                }
            };
            a.smooth = a.back != a.at;
            b.smooth = b.on != b.at;
            a.on = add(a.at, mul(way(a.at, a.back, before), reach));
            b.back = add(b.at, mul(way(b.at, b.on, after), reach));
        }
        Joint::Middle => {
            let mid = mul(add(a.at, b.at), 0.5);
            drag(a, 0, mid, false);
            drag(b, 0, mid, false);
        }
    }
}

/// A curve of anchors for a line drawn as points: corners where it turns sharply, smooth curves
/// where it bends gently (a circle drawn as many short sides becomes a few smooth anchors).
pub fn from_points(points: &[P], closed: bool) -> Vec<Anchor> {
    // Drawn as straight sides meeting at real corners (a rectangle, a polygon): a corner at each.
    let n = points.len();
    let turn_at = |i: usize| {
        let (a, c, b) = (points[(i + n - 1) % n], points[i], points[(i + 1) % n]);
        let (u, w) = (sub(c, a), sub(b, c));
        (u[0] * w[1] - u[1] * w[0]).atan2(dot(u, w)).abs().to_degrees()
    };
    let inner = if closed { 0..n } else { 1..n.saturating_sub(1) };
    if n >= 2 && inner.clone().all(|i| turn_at(i) > 30.0) {
        return points.iter().map(|p| Anchor::corner(*p)).collect();
    }
    let size = points.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p[0]).min(p[1]), hi.max(p[0]).max(p[1])));
    // Close enough not to be seen, loose enough not to follow every short side.
    let tol = ((size.1 - size.0).abs() * 1.5e-3).max(crate::geom::NEAR);
    fit(points, closed, tol, 30.0)
}

/// A point on the cubic from `p` to `q` with controls `c1`, `c2`.
pub fn at(p: P, c1: P, c2: P, q: P, t: f64) -> P {
    let s = 1.0 - t;
    let (a, b, c, d) = (s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t);
    [a * p[0] + b * c1[0] + c * c2[0] + d * q[0], a * p[1] + b * c1[1] + c * c2[1] + d * q[1]]
}

/// The lines the curve draws: points close along each piece.
pub fn sample(anchors: &[Anchor], closed: bool) -> Vec<P> {
    let n = anchors.len();
    if n == 0 {
        return Vec::new();
    }
    let mut out = vec![anchors[0].at];
    let pieces = if closed { n } else { n - 1 };
    for i in 0..pieces {
        let (a, b) = (anchors[i], anchors[(i + 1) % n]);
        // More points on a longer, more bent piece.
        let span = len(sub(a.on, a.at)) + len(sub(b.back, a.on)) + len(sub(b.at, b.back));
        let chord = len(sub(b.at, a.at));
        let steps = if span - chord < crate::geom::ROUNDING * span.max(1.0) {
            1
        } else {
            ((span / chord.max(crate::geom::SAME)).sqrt() * 16.0).clamp(8.0, 64.0) as usize
        };
        for k in 1..=steps {
            out.push(at(a.at, a.on, b.back, b.at, k as f64 / steps as f64));
        }
    }
    if closed && out.len() > 1 {
        out.pop();
    }
    out
}

/// Anchors for a smooth curve through `points` (each one an anchor), handles along the line from
/// its neighbours, as the curve tool draws.
pub fn through(points: &[P], closed: bool) -> Vec<Anchor> {
    let n = points.len();
    if n < 2 {
        return points.iter().map(|p| Anchor::corner(*p)).collect();
    }
    (0..n)
        .map(|i| {
            let p = points[i];
            let (prev, next) = if closed {
                (points[(i + n - 1) % n], points[(i + 1) % n])
            } else {
                (points[i.saturating_sub(1)], points[(i + 1).min(n - 1)])
            };
            let ends = !closed && (i == 0 || i == n - 1);
            let tangent = mul(sub(next, prev), 1.0 / 6.0);
            if ends {
                // The ends: a third of the way to the neighbour.
                let other = if i == 0 { points[1] } else { points[n - 2] };
                let h = add(p, mul(sub(other, p), 1.0 / 3.0));
                return if i == 0 {
                    Anchor { at: p, back: p, on: h, smooth: false, smart: false }
                } else {
                    Anchor { at: p, back: h, on: p, smooth: false, smart: false }
                };
            }
            Anchor { at: p, back: sub(p, tangent), on: add(p, tangent), smooth: true, smart: false }
        })
        .collect()
}

/// Few anchors for a line drawn by hand (`points`), the curve kept within `tol` of it; turns of more
/// than `corner_degrees` stay corners. After Philip J. Schneider's curve fitting (Graphics Gems, 1990).
pub fn fit(points: &[P], closed: bool, tol: f64, corner_degrees: f64) -> Vec<Anchor> {
    let mut pts: Vec<P> = Vec::with_capacity(points.len());
    for p in points {
        if pts.last().is_none_or(|q: &P| len(sub(*p, *q)) > crate::geom::SAME) {
            pts.push(*p);
        }
    }
    if closed && pts.len() > 2 {
        pts.push(pts[0]);
    }
    if pts.len() < 2 {
        return pts.iter().map(|p| Anchor::corner(*p)).collect();
    }
    if pts.len() == 2 {
        return vec![Anchor::corner(pts[0]), Anchor::corner(pts[1])];
    }
    // Split at the corners; each run fitted on its own.
    let corners = crate::fit::sharp_corners(&pts, false, tol, corner_degrees);
    let mut bounds = vec![0];
    bounds.extend(corners.iter().copied().filter(|c| *c > 0 && *c < pts.len() - 1));
    // A loop is split where it is farthest from its start too (smoothly): one piece of curve can't
    // go all the way round.
    let mut smooth_splits: Vec<usize> = Vec::new();
    if closed && pts.len() > 4 {
        let far = (1..pts.len() - 1).max_by(|a, b| len(sub(pts[*a], pts[0])).total_cmp(&len(sub(pts[*b], pts[0])))).unwrap_or(1);
        if !bounds.contains(&far) {
            bounds.push(far);
            smooth_splits.push(far);
        }
        bounds.sort_unstable();
    }
    bounds.push(pts.len() - 1);
    let mut pieces: Vec<[P; 4]> = Vec::new();
    let mut corner_after: Vec<bool> = Vec::new();
    for (k, w) in bounds.windows(2).enumerate() {
        let run = &pts[w[0]..=w[1]];
        let before = pieces.len();
        fit_run(run, tol, &mut pieces);
        let made = pieces.len() - before;
        for j in 0..made {
            // The last piece of a run ends on a corner (unless it ends the line, or the run was only
            // split to go round a loop).
            corner_after.push(j == made - 1 && k + 2 < bounds.len() && !smooth_splits.contains(&w[1]));
        }
    }
    let mut anchors = vec![Anchor { at: pieces[0][0], back: pieces[0][0], on: pieces[0][1], smooth: false, smart: false }];
    for (i, piece) in pieces.iter().enumerate() {
        let next = pieces.get(i + 1);
        anchors.push(Anchor {
            at: piece[3],
            back: piece[2],
            on: next.map_or(piece[3], |n| n[1]),
            smooth: next.is_some() && !corner_after[i],
            smart: false,
        });
    }
    if closed && anchors.len() > 2 {
        // The last anchor is the first again: one anchor, a corner where the line began and ended.
        // More than two anchors, checked just above.
        let last = anchors.pop().unwrap();
        anchors[0].back = last.back;
    }
    // A smooth anchor's handles in one straight line through it.
    for a in anchors.iter_mut().filter(|a| a.smooth) {
        let dir = unit(sub(a.on, a.back));
        if len(dir) > 0.5 {
            let (lb, lo) = (len(sub(a.back, a.at)), len(sub(a.on, a.at)));
            a.back = sub(a.at, mul(dir, lb));
            a.on = add(a.at, mul(dir, lo));
        }
    }
    anchors
}

/// Pieces of curve for one run between corners.
fn fit_run(d: &[P], tol: f64, out: &mut Vec<[P; 4]>) {
    let run: f64 = d.windows(2).map(|w| len(sub(w[1], w[0]))).sum();
    let span = (tol * 8.0).min(run / 3.0);
    let t1 = end_direction(d.iter().copied(), span);
    let t2 = end_direction(d.iter().rev().copied(), span);
    fit_cubic(d, t1, t2, tol * tol, out, 0);
}

/// The direction a line leaves its first point in, read over its first `span` of length: a small
/// parabola laid through those points (by least squares, from the first point), whose slope at the
/// start is the answer. A hand's shake and the line's bend both fool the next point alone.
fn end_direction(pts: impl Iterator<Item = P>, span: f64) -> P {
    let mut pts = pts;
    let Some(first) = pts.next() else { return [1.0, 0.0] };
    let (mut s, mut prev) = (0.0, first);
    // Sums for the two unknowns b and c of  p(s) - first = b s + c s².
    let (mut s2, mut s3, mut s4) = (0.0, 0.0, 0.0);
    let (mut xs, mut xs2) = ([0.0; 2], [0.0; 2]);
    let mut count = 0;
    let mut nearest = first;
    for p in pts {
        s += len(sub(p, prev));
        prev = p;
        if count == 0 {
            nearest = p;
        }
        if count >= 2 && s > span {
            break;
        }
        let q = sub(p, first);
        s2 += s * s;
        s3 += s * s * s;
        s4 += s * s * s * s;
        for k in 0..2 {
            xs[k] += q[k] * s;
            xs2[k] += q[k] * s * s;
        }
        count += 1;
    }
    let det = s2 * s4 - s3 * s3;
    if count >= 2 && det.abs() > 1e-18 * s4.max(1e-300) {
        let b = [(xs[0] * s4 - xs2[0] * s3) / det, (xs[1] * s4 - xs2[1] * s3) / det];
        if len(b) > crate::geom::NIL {
            return unit(b);
        }
    }
    unit(sub(nearest, first))
}

fn chord_params(d: &[P]) -> Vec<f64> {
    let mut u = vec![0.0];
    for w in d.windows(2) {
        u.push(u.last().copied().unwrap_or(0.0) + len(sub(w[1], w[0])));
    }
    let total = u.last().copied().unwrap_or(1.0).max(crate::geom::NIL);
    u.iter().map(|x| x / total).collect()
}

fn generate(d: &[P], u: &[f64], t1: P, t2: P) -> [P; 4] {
    let (first, last) = (d[0], d[d.len() - 1]);
    let (mut c00, mut c01, mut c11, mut x0, mut x1) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (p, &t) in d.iter().zip(u) {
        let s = 1.0 - t;
        let (b0, b1, b2, b3) = (s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t);
        let a1 = mul(t1, b1);
        let a2 = mul(t2, b2);
        c00 += dot(a1, a1);
        c01 += dot(a1, a2);
        c11 += dot(a2, a2);
        let tmp = sub(*p, add(add(mul(first, b0 + b1), mul(last, b2 + b3)), [0.0, 0.0]));
        x0 += dot(a1, tmp);
        x1 += dot(a2, tmp);
    }
    let det = c00 * c11 - c01 * c01;
    let seg = len(sub(last, first));
    let (mut al, mut ar) =
        if det.abs() > crate::geom::NIL { ((x0 * c11 - x1 * c01) / det, (c00 * x1 - c01 * x0) / det) } else { (0.0, 0.0) };
    if al < 1e-6 * seg || ar < 1e-6 * seg || al > seg * 4.0 || ar > seg * 4.0 {
        al = seg / 3.0;
        ar = seg / 3.0;
    }
    [first, add(first, mul(t1, al)), add(last, mul(t2, ar)), last]
}

fn worst(d: &[P], bez: &[P; 4], u: &[f64]) -> (f64, usize) {
    let mut most = (0.0, d.len() / 2);
    for (i, (p, &t)) in d.iter().zip(u).enumerate() {
        let q = at(bez[0], bez[1], bez[2], bez[3], t);
        let e = dot(sub(q, *p), sub(q, *p));
        if e >= most.0 {
            most = (e, i);
        }
    }
    most
}

fn newton(bez: &[P; 4], p: P, t: f64) -> f64 {
    let q = at(bez[0], bez[1], bez[2], bez[3], t);
    let s = 1.0 - t;
    let d1 = add(add(mul(sub(bez[1], bez[0]), 3.0 * s * s), mul(sub(bez[2], bez[1]), 6.0 * s * t)), mul(sub(bez[3], bez[2]), 3.0 * t * t));
    let d2 = add(mul(add(sub(bez[2], mul(bez[1], 2.0)), bez[0]), 6.0 * s), mul(add(sub(bez[3], mul(bez[2], 2.0)), bez[1]), 6.0 * t));
    let num = dot(sub(q, p), d1);
    let den = dot(d1, d1) + dot(sub(q, p), d2);
    if den.abs() < crate::geom::NIL {
        t
    } else {
        (t - num / den).clamp(0.0, 1.0)
    }
}

fn fit_cubic(d: &[P], t1: P, t2: P, err: f64, out: &mut Vec<[P; 4]>, depth: usize) {
    let n = d.len();
    if n == 2 || depth > 24 {
        let dist = len(sub(d[n - 1], d[0])) / 3.0;
        out.push([d[0], add(d[0], mul(t1, dist)), add(d[n - 1], mul(t2, dist)), d[n - 1]]);
        return;
    }
    let mut u = chord_params(d);
    let mut bez = generate(d, &u, t1, t2);
    let (mut e, mut split) = worst(d, &bez, &u);
    if e < err {
        out.push(bez);
        return;
    }
    if e < err * 16.0 {
        for _ in 0..6 {
            u = d.iter().zip(&u).map(|(p, &t)| newton(&bez, *p, t)).collect();
            bez = generate(d, &u, t1, t2);
            (e, split) = worst(d, &bez, &u);
            if e < err {
                out.push(bez);
                return;
            }
        }
    }
    let split = split.clamp(1, n - 2);
    let centre = unit(sub(d[split - 1], d[split + 1]));
    let centre = if len(centre) < 0.5 { unit(sub(d[split - 1], d[split])) } else { centre };
    fit_cubic(&d[..=split], t1, centre, err, out, depth + 1);
    fit_cubic(&d[split..], mul(centre, -1.0), t2, err, out, depth + 1);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{NEAR, ROUNDING, SAME};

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
        let pts: Vec<P> = (0..=120)
            .map(|i| [100.0 + i as f64 * 3.0, 200.0 + (i as f64 * 0.08).sin() * 60.0 + if i % 3 == 0 { 0.8 } else { 0.0 }])
            .collect();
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
}
