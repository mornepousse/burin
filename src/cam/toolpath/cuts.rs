//! A toolpath taken apart into its cuts, toolpaths merged cut by cut, and how long the moves take.

use super::*;

/// The usual allowance: time spent cutting and lifting counts this many times over.
const TIME_ALLOWANCE: f64 = 2.0;
/// The speed of fast moves it assumes unless told otherwise, in millimetres a minute (100 a second).
pub const RAPID_RATE_MM: f64 = 6000.0;

/// What a move does, for drawing: each kind has its own colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveKind {
    Cut = 0,
    Rapid = 1,
    /// Cutting straight down.
    Plunge = 2,
    /// Fast, straight up.
    Retract = 3,
    /// At cutting speed from one cut to the next without lifting.
    Join = 4,
}

/// One stretch of cutting: where the tool arrives by fast move, then everything until it next moves fast.
#[derive(Clone, Debug)]
pub struct Cut {
    pub toolpath: usize,
    pub number: usize,
    pub moves: Vec<Move>,
}

pub fn move_kind(from: [f64; 3], m: &Move) -> MoveKind {
    let still = (m.p[0] - from[0]).hypot(m.p[1] - from[1]) < crate::geom::SAME;
    if m.join && !m.rapid {
        return MoveKind::Join;
    }
    match (m.rapid, still) {
        (true, true) if m.p[2] > from[2] => MoveKind::Retract,
        (true, _) => MoveKind::Rapid,
        (false, true) if m.p[2] < from[2] => MoveKind::Plunge,
        (false, _) => MoveKind::Cut,
    }
}

/// The stretches of cutting in a toolpath, in order.
pub fn cuts_of(moves: &[Move], toolpath: usize) -> Vec<Cut> {
    let mut cuts: Vec<Cut> = Vec::new();
    let mut open = false;
    let mut last: Option<[f64; 3]> = None;
    for m in working_moves(moves) {
        if m.rapid {
            open = false;
        } else {
            if !open {
                let number = cuts.len();
                cuts.push(Cut { toolpath, number, moves: vec![Move { p: last.unwrap_or(m.p), rapid: true, join: false }] });
                open = true;
            }
            if let Some(cut) = cuts.last_mut() {
                cut.moves.push(*m);
            }
        }
        last = Some(m.p);
    }
    cuts
}

/// The moves of several toolpaths as one, joined the way the tool gets to any other cut.
pub fn merged_moves(lists: &[&[Move]], choices: OrderChoices, by_part: bool, machine: Machine, metric: bool) -> Vec<Move> {
    let same_spot = if metric { SAME_SPOT_MM } else { SAME_SPOT_MM / 25.4 };
    let cuts: Vec<Cut> = lists.iter().enumerate().flat_map(|(t, moves)| cuts_of(moves, t)).collect();
    // Cuts that go on from where the one before stopped (a peck drill's pecks down one hole) are
    // ordered as one and stay as they were: a later one made first would go fast into material
    // the earlier ones were to take.
    let mut runs: Vec<(Cut, Vec<usize>)> = Vec::new();
    for (i, cut) in cuts.iter().enumerate() {
        let entry = cut.moves[0].p;
        match runs.last_mut().filter(|(run, _)| {
            let end = run.moves[run.moves.len() - 1].p;
            run.toolpath == cut.toolpath && (end[0] - entry[0]).hypot(end[1] - entry[1]) < same_spot
        }) {
            Some((run, members)) => {
                run.moves.extend_from_slice(&cut.moves[1..]);
                members.push(i);
            }
            None => runs.push((cut.clone(), vec![i])),
        }
    }
    let (whole, members): (Vec<Cut>, Vec<Vec<usize>>) = runs.into_iter().unzip();
    let order = merge_order(&whole, lists.len(), choices, by_part, machine.home(), same_spot);
    join_cuts(order.iter().flat_map(|r| members[*r].iter().map(|i| &cuts[*i])), machine, same_spot)
}

/// A toolpath's moves from one of its cuts on (counted from 0), reached the way any cut is.
pub fn moves_from_cut(moves: &[Move], first: usize, machine: Machine, metric: bool) -> Vec<Move> {
    let same_spot = if metric { SAME_SPOT_MM } else { SAME_SPOT_MM / 25.4 };
    let cuts = cuts_of(moves, 0);
    join_cuts(cuts.iter().skip(first), machine, same_spot)
}

/// Cuts one after another, from home and back, with the usual way between them.
pub fn join_cuts<'a>(cuts: impl IntoIterator<Item = &'a Cut>, machine: Machine, same_spot: f64) -> Vec<Move> {
    let safe = machine.safe_z();
    let mut out = vec![Move { p: machine.home(), rapid: true, join: false }];
    let mut at = machine.home();
    for cut in cuts {
        let entry = cut.moves[0].p;
        let apart = (at[0] - entry[0]).powi(2) + (at[1] - entry[1]).powi(2) + (at[2] - entry[2]).powi(2);
        if apart >= 0.00000001 {
            if at[2] < safe && (at[0] - entry[0]).hypot(at[1] - entry[1]) < same_spot {
                // Right where the last cut ended. Straight up is a lift, fast as it was before the
                // cuts were taken apart (a peck drill's lift between two pecks); further down
                // there may be material no cut has taken yet, so the tool cuts its way.
                out.push(Move { p: entry, rapid: entry[2] > at[2], join: false });
            } else {
                if at[2] < safe {
                    out.push(Move { p: [at[0], at[1], safe], rapid: true, join: false });
                }
                out.push(Move { p: [entry[0], entry[1], safe], rapid: true, join: false });
                if entry[2] != safe {
                    out.push(Move { p: entry, rapid: true, join: false });
                }
            }
        }
        out.extend_from_slice(&cut.moves[1..]);
        at = cut.moves[cut.moves.len() - 1].p;
    }
    if at[2] < safe {
        out.push(Move { p: [at[0], at[1], safe], rapid: true, join: false });
    }
    out.push(Move { p: machine.home(), rapid: true, join: false });
    out
}

/// Estimated machining time, in seconds: cuts, plunges and lifts with the allowance, then fast moves
/// and pauses as they are. Lifts go at the fast rate.
pub fn estimate_seconds(moves: &[Move], tool: &Tool, rapid_rate: f64, dwell: f64) -> f64 {
    estimate_with(moves, tool, rapid_rate, dwell, None)
}

/// The same, with the moves near tight corners at their lower rate (`slow_corners`).
pub fn estimate_with(moves: &[Move], tool: &Tool, rapid_rate: f64, dwell: f64, slow: Option<&SlowMoves>) -> f64 {
    let (mut working, mut fast, mut paused) = (0.0, 0.0, 0.0);
    for (i, w) in moves.windows(2).enumerate() {
        let (a, b) = (w[0].p, w[1].p);
        let flat = (b[0] - a[0]).hypot(b[1] - a[1]);
        let rise = b[2] - a[2];
        let length = flat.hypot(rise);
        let minutes = |rate: f64| length / rate.max(1e-4);
        if w[1].rapid {
            if flat < crate::geom::SAME && rise > 0.0 {
                working += minutes(rapid_rate);
            } else {
                fast += minutes(rapid_rate);
            }
        } else {
            working += minutes(if flat < crate::geom::SAME && rise < 0.0 { tool.plunge } else { tool.feed * SlowMoves::share_at(slow, b) });
            if flat < crate::geom::SAME && moves.get(i + 2).is_some_and(|n| n.rapid) {
                paused += dwell;
            }
        }
    }
    (working * 60.0 * TIME_ALLOWANCE).trunc() + fast * 60.0 + paused
}

/// Machining time, in seconds, worked out the way a machine moves: each move at its rate (the
/// feed, the plunge, or the fast rate; never past `max_feed`, 0 for none), speeding up and slowing
/// down at `accel` (in the job's units a second squared), carrying its speed through gentle bends
/// and slowing for sharp ones, stopping where it turns back or pauses. Rates are a minute.
pub fn estimate_moving(
    moves: &[Move],
    tool: &Tool,
    rapid_rate: f64,
    max_feed: f64,
    accel: f64,
    dwell: f64,
    slow: Option<&SlowMoves>,
) -> f64 {
    if accel <= 0.0 {
        return estimate_with(moves, tool, rapid_rate, dwell, slow);
    }
    let cap = |r: f64| if max_feed > 0.0 { r.min(max_feed) } else { r };
    // Each move: its length, its top speed (a second) and its direction.
    let mut legs: Vec<(f64, f64, [f64; 3])> = Vec::new();
    let mut paused = 0.0;
    let mut stops: Vec<bool> = Vec::new();
    for (i, w) in moves.windows(2).enumerate() {
        let (a, b) = (w[0].p, w[1].p);
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if length < crate::geom::NIL {
            continue;
        }
        let flat = d[0].hypot(d[1]);
        let rate = if w[1].rapid {
            rapid_rate
        } else if flat < crate::geom::SAME && d[2] < 0.0 {
            cap(tool.plunge)
        } else {
            cap(tool.feed * SlowMoves::share_at(slow, b))
        };
        let pause = !w[1].rapid && flat < crate::geom::SAME && moves.get(i + 2).is_some_and(|n| n.rapid);
        if pause {
            paused += dwell;
        }
        legs.push((length, rate.max(1e-4) / 60.0, [d[0] / length, d[1] / length, d[2] / length]));
        stops.push(pause);
    }
    let n = legs.len();
    if n == 0 {
        return paused;
    }
    // The fastest speed through each joint: the slower leg's, less as the turn sharpens.
    let mut joint = vec![0.0; n + 1];
    for i in 1..n {
        let (u, w) = (legs[i - 1].2, legs[i].2);
        let cos = u[0] * w[0] + u[1] * w[1] + u[2] * w[2];
        let changes_kind = (legs[i - 1].1 - legs[i].1).abs() > crate::geom::SAME;
        joint[i] =
            if stops[i - 1] { 0.0 } else { legs[i - 1].1.min(legs[i].1) * cos.clamp(0.0, 1.0).powi(if changes_kind { 2 } else { 4 }) };
    }
    // What can be reached speeding up from the start, then slowing down to each stop.
    for i in 0..n {
        joint[i + 1] = joint[i + 1].min((joint[i] * joint[i] + 2.0 * accel * legs[i].0).sqrt());
    }
    for i in (0..n).rev() {
        joint[i] = joint[i].min((joint[i + 1] * joint[i + 1] + 2.0 * accel * legs[i].0).sqrt());
    }
    let mut time = paused;
    for (i, (length, top, _)) in legs.iter().enumerate() {
        let (u, w) = (joint[i], joint[i + 1]);
        let peak = ((2.0 * accel * length + u * u + w * w) / 2.0).sqrt();
        time += if peak <= *top {
            (2.0 * peak - u - w) / accel
        } else {
            let up = (top * top - u * u) / (2.0 * accel);
            let down = (top * top - w * w) / (2.0 * accel);
            (top - u) / accel + (top - w) / accel + (length - up - down).max(0.0) / top
        };
    }
    time
}

/// The order to make the cuts of several toolpaths in. With `by_part`, what lies inside a closed cut
/// stays with it, and within a part the toolpaths keep their order.
fn merge_order(cuts: &[Cut], toolpaths: usize, choices: OrderChoices, by_part: bool, from: [f64; 3], same_spot: f64) -> Vec<usize> {
    let shapes: Vec<(Vec<P>, bool)> = cuts.iter().map(|c| seen_from_above(c, same_spot)).collect();
    let items: Vec<Placed> = shapes.iter().map(placed).collect();
    let spot = [from[0], from[1]];
    if !by_part {
        let all: Vec<usize> = (0..cuts.len()).collect();
        return order_level(&items, &all, choices, spot);
    }
    let parent = holders(&shapes, &items);
    let top_of = |mut i: usize| {
        while let Some(p) = parent[i] {
            i = p;
        }
        i
    };
    let tops: Vec<usize> = (0..cuts.len()).filter(|i| parent[*i].is_none()).collect();
    let mut parts: Vec<Vec<usize>> = order_level(&items, &tops, choices, spot)
        .into_iter()
        .map(|t| {
            let mut part: Vec<usize> = (0..cuts.len()).filter(|i| top_of(*i) == t).collect();
            part.sort_by_key(|i| (cuts[*i].toolpath, cuts[*i].number));
            part
        })
        .collect();
    let none_chosen = !(choices.left_to_right || choices.bottom_to_top || choices.grid || choices.shortest);
    if none_chosen {
        let row = |part: &Vec<usize>| {
            let mut r = vec![-1i64; toolpaths];
            for i in part {
                let t = cuts[*i].toolpath;
                let n = cuts[*i].number as i64;
                if r[t] < 0 || r[t] > n {
                    r[t] = n;
                }
            }
            r
        };
        // One at a time: these comparisons don't make a strict ranking when parts share no toolpath.
        let mut sorted: Vec<(Vec<i64>, Vec<usize>)> = Vec::with_capacity(parts.len());
        for part in parts {
            let r = row(&part);
            let at = sorted.iter().position(|(other, _)| part_before(&r, other)).unwrap_or(sorted.len());
            sorted.insert(at, (r, part));
        }
        parts = sorted.into_iter().map(|(_, part)| part).collect();
    }
    parts.into_iter().flatten().collect()
}

/// A cut seen from above, for ordering: once round if it comes back to where it began.
fn seen_from_above(cut: &Cut, same_spot: f64) -> (Vec<P>, bool) {
    let mut pts: Vec<P> = Vec::with_capacity(cut.moves.len());
    for m in &cut.moves[1..] {
        let p = [m.p[0], m.p[1]];
        if pts.last().is_none_or(|l| (l[0] - p[0]).hypot(l[1] - p[1]) >= same_spot) {
            pts.push(p);
        }
    }
    if pts.is_empty() {
        pts.push([cut.moves[0].p[0], cut.moves[0].p[1]]);
    }
    let start = pts[0];
    match (3..pts.len()).find(|k| (pts[*k][0] - start[0]).hypot(pts[*k][1] - start[1]) < same_spot) {
        Some(k) => {
            pts.truncate(k);
            (pts, true)
        }
        None => (pts, false),
    }
}

/// Whether a part comes before another when no order was asked for: at the first toolpath they both
/// have cuts in, the earlier cut goes first; with none in common, the part in the earlier toolpath.
fn part_before(a: &[i64], b: &[i64]) -> bool {
    if let Some(k) = (0..a.len()).find(|k| a[*k] >= 0 && b[*k] >= 0) {
        return a[k] < b[k];
    }
    for k in 0..a.len() {
        if a[k] < 0 && b[k] >= 0 {
            return false;
        }
        if b[k] < 0 && a[k] >= 0 {
            return true;
        }
    }
    false
}
