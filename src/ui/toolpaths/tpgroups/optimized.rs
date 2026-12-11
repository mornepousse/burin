//! A group cut as one run: its toolpaths' cuts put in the order that travels least.

use super::route::route;
use crate::project::Toolpath;
use crate::ui::app::*;
use std::hash::{Hash, Hasher};

impl App {
    pub(crate) fn group_optimized(&self, name: &str) -> bool {
        self.doc.optimized_groups.iter().any(|g| g == name)
    }

    pub(crate) fn set_group_optimized(&mut self, name: &str, on: bool) {
        if self.group_optimized(name) == on {
            return;
        }
        self.checkpoint();
        if on {
            self.doc.optimized_groups.push(name.to_string());
        } else {
            self.doc.optimized_groups.retain(|g| g != name);
        }
        self.dirty = true;
    }

    /// The toolpaths going in the machine file with the optimised groups put in order: in each
    /// such group, the toolpaths of one kind (same cutter and rates) are cut together, the nearest
    /// part next, each part's cuts kept together in their order; each kind in the order it first
    /// comes in the group, starting where the one before ended. None when no group asks for it.
    pub(crate) fn optimized_for_output(&self, chosen: &[&Toolpath]) -> Option<Vec<Toolpath>> {
        self.optimized_with_origin(chosen).map(|list| list.into_iter().map(|(_, t)| t).collect())
    }

    /// The same, each with where its first toolpath is in `chosen`.
    pub(in crate::ui::toolpaths) fn optimized_with_origin(&self, chosen: &[&Toolpath]) -> Option<Vec<(usize, Toolpath)>> {
        if !chosen.iter().any(|t| t.group.as_deref().is_some_and(|g| self.group_optimized(g))) {
            return None;
        }
        // Worked out once for the same toolpaths: windows ask again at every frame.
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for t in chosen {
            (std::sync::Arc::as_ptr(&t.moves) as usize, t.moves.len(), &t.group, &t.op.name).hash(&mut h);
        }
        self.doc.optimized_groups.hash(&mut h);
        let m = self.doc.machine_on_job();
        for v in [m.home()[0], m.home()[1], m.home()[2], m.safe_z()] {
            v.to_bits().hash(&mut h);
        }
        let key = h.finish();
        if let Some((k, list)) = self.tp_list.optimized.borrow().as_ref() {
            if *k == key {
                return Some(list.clone());
            }
        }
        let list = self.optimized_uncached(chosen);
        *self.tp_list.optimized.borrow_mut() = Some((key, list.clone()));
        Some(list)
    }

    fn optimized_uncached(&self, chosen: &[&Toolpath]) -> Vec<(usize, Toolpath)> {
        let machine = self.doc.machine_on_job();
        let mut out: Vec<(usize, Toolpath)> = Vec::new();
        let mut at = machine.home();
        let mut i = 0;
        while i < chosen.len() {
            let t = chosen[i];
            let Some(g) = t.group.clone().filter(|g| self.group_optimized(g)) else {
                if let Some(m) = t.moves.iter().rev().find(|m| !m.rapid) {
                    at = m.p;
                }
                out.push((i, t.clone()));
                i += 1;
                continue;
            };
            // The run of this group's toolpaths, then its tools in the order they first come.
            let mut end = i;
            while end < chosen.len() && chosen[end].group.as_deref() == Some(g.as_str()) {
                end += 1;
            }
            let run = &chosen[i..end];
            let mut kinds: Vec<Vec<&Toolpath>> = Vec::new();
            for t in run {
                match kinds.iter_mut().find(|k| same_run(k[0], t)) {
                    Some(k) => k.push(t),
                    None => kinds.push(vec![t]),
                }
            }
            for kind in kinds {
                let first = kind[0];
                let lists: Vec<&[crate::cam::toolpath::Move]> = kind.iter().map(|t| t.moves.as_slice()).collect();
                if lists.iter().all(|m| crate::cam::toolpath::cuts_of(m, 0).is_empty()) {
                    continue;
                }
                // Part by part: each part's cuts in the list's order (passes depth by depth), the
                // parts in the shortest way found, from where the tool before ended.
                let metric = first.op.tool.metric;
                let same_spot = if metric { crate::cam::toolpath::SAME_SPOT_MM } else { crate::cam::toolpath::SAME_SPOT_MM / 25.4 };
                let ordered = parts_in_order(&lists, at);
                let moves = std::sync::Arc::new(crate::cam::toolpath::join_cuts(ordered.iter(), machine, same_spot));
                if let Some(m) = moves.iter().rev().find(|m| !m.rapid) {
                    at = m.p;
                }
                let mut joined = first.clone();
                if kind.len() > 1 {
                    // Named by its kind of cut when they share one, else by its tool.
                    let one_kind = kind.iter().all(|t| t.op.kind == first.op.kind);
                    joined.op.name =
                        format!("{} - {}", g, if one_kind { first.op.kind.title().to_string() } else { first.op.tool.name.clone() });
                }
                joined.moves = moves.clone();
                joined.kept_moves = Some(moves);
                joined.kept_steps = None;
                let origin = chosen.iter().position(|c| std::ptr::eq(*c, first)).unwrap_or(i);
                out.push((origin, joined));
            }
            i = end;
        }
        out
    }
}

/// A box seen from above: its lowest and highest corners.
type Box2 = ([f64; 2], [f64; 2]);

/// The cuts of one tool's toolpaths, part by part. A part is the cuts that overlap seen from above
/// (a pocket's passes, the holes and pockets inside an outline and the outline itself); its cuts go
/// in the order of the list, so a pocket listed before its outline is cut first, each pass before
/// the deeper one. The parts go in the shortest way found, starting from `from`.
fn parts_in_order(lists: &[&[crate::cam::toolpath::Move]], from: [f64; 3]) -> Vec<crate::cam::toolpath::Cut> {
    let cuts: Vec<crate::cam::toolpath::Cut> = lists.iter().enumerate().flat_map(|(t, m)| crate::cam::toolpath::cuts_of(m, t)).collect();
    if cuts.is_empty() {
        return cuts;
    }
    // Each cut's box seen from above.
    let boxes = boxes_from_above(&cuts);
    // Overlapping boxes make one part: swept from left to right, so only neighbours are compared.
    let mut parts = parts_of(&boxes);
    // In each part: the list's order, then each toolpath's own order.
    for part in &mut parts {
        part.sort_by_key(|i| (cuts[*i].toolpath, cuts[*i].number));
    }
    let starts: Vec<[f64; 2]> = parts.iter().map(|p| xy(cuts[p[0]].moves[0].p)).collect();
    let ends: Vec<[f64; 2]> = parts.iter().map(|p| xy(cuts[p[p.len() - 1]].moves[cuts[p[p.len() - 1]].moves.len() - 1].p)).collect();
    let order = route(&starts, &ends, xy(from));
    let mut slots: Vec<Option<crate::cam::toolpath::Cut>> = cuts.into_iter().map(Some).collect();
    order.into_iter().flat_map(|k| parts[k].clone()).filter_map(|i| slots[i].take()).collect()
}

/// Each cut's box seen from above.
fn boxes_from_above(cuts: &[crate::cam::toolpath::Cut]) -> Vec<Box2> {
    cuts.iter()
        .map(|c| {
            let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
            for m in &c.moves {
                for k in 0..2 {
                    lo[k] = lo[k].min(m.p[k]);
                    hi[k] = hi[k].max(m.p[k]);
                }
            }
            (lo, hi)
        })
        .collect()
}

/// The cuts gathered in parts: those whose boxes overlap, directly or through others.
fn parts_of(boxes: &[Box2]) -> Vec<Vec<usize>> {
    let mut root: Vec<usize> = (0..boxes.len()).collect();
    let mut by_left: Vec<usize> = (0..boxes.len()).collect();
    by_left.sort_by(|a, b| boxes[*a].0[0].total_cmp(&boxes[*b].0[0]));
    let hair = 1e-9;
    for (n, &a) in by_left.iter().enumerate() {
        for &b in &by_left[n + 1..] {
            if boxes[b].0[0] > boxes[a].1[0] + hair {
                break;
            }
            let overlap_y = boxes[b].0[1] <= boxes[a].1[1] + hair && boxes[a].0[1] <= boxes[b].1[1] + hair;
            if overlap_y {
                let (ra, rb) = (root_of(&mut root, a), root_of(&mut root, b));
                if ra != rb {
                    root[ra.max(rb)] = ra.min(rb);
                }
            }
        }
    }
    let mut parts: Vec<Vec<usize>> = Vec::new();
    let mut part_of: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    for i in 0..boxes.len() {
        let r = root_of(&mut root, i);
        let k = *part_of.entry(r).or_insert_with(|| {
            parts.push(Vec::new());
            parts.len() - 1
        });
        parts[k].push(i);
    }
    parts
}

/// The cut that stands for the part cut `i` is in.
fn root_of(root: &mut [usize], mut i: usize) -> usize {
    while root[i] != i {
        root[i] = root[root[i]];
        i = root[i];
    }
    i
}

fn xy(p: [f64; 3]) -> [f64; 2] {
    [p[0], p[1]]
}

/// Toolpaths whose cuts can go together in one run of the machine, whatever kind of cut they are:
/// the same cutter and the same rates.
fn same_run(a: &Toolpath, b: &Toolpath) -> bool {
    let (s, t) = (&a.op.tool, &b.op.tool);
    s.same_cutter(t)
        && (s.feed - t.feed).abs() < crate::geom::SAME
        && (s.plunge - t.plunge).abs() < crate::geom::SAME
        && (s.rpm - t.rpm).abs() < crate::geom::SAME
}
