//! Toolpaths merged cut by cut: the order the cuts go in, and the moves that join them.

use super::*;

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
