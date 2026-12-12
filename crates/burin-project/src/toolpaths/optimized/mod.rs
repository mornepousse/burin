//! A group cut as one run: its toolpaths' cuts put in the order that travels least.

use crate::{Doc, Toolpath};
use burin_base::sets::set_root;
use burin_cam::toolpath::{Held, JobSize, Op, OpKind, StartAt};
use entries::{shortest, Way};
use last_hold::end_where_held;

mod entries;
mod last_hold;

/// Where the tool is between the toolpaths of a machine file, and what is already cut through.
struct Run<'a> {
    doc: &'a Doc,
    machine: burin_cam::toolpath::Machine,
    at: [f64; 3],
    held: Held,
}

/// The toolpaths `chosen` for the machine file with the optimised groups put in order: in each such
/// group, the toolpaths of one kind (same cutter and rates) are cut together, the nearest part
/// next, each part's cuts kept together in their order; each kind in the order it first comes in
/// the group, starting where the one before ended. Each with where its first toolpath is in `chosen`.
pub fn optimized(doc: &Doc, chosen: &[&Toolpath]) -> Vec<(usize, Toolpath)> {
    let machine = doc.machine_on_job();
    let held = Held::new(&JobSize::new(doc.job.width, doc.job.height, doc.job.thickness));
    let mut run = Run { doc, machine, at: machine.home(), held };
    let mut out: Vec<(usize, Toolpath)> = Vec::new();
    let mut i = 0;
    while i < chosen.len() {
        let t = chosen[i];
        let Some(g) = t.group.clone().filter(|g| doc.toolpath_groups().is_optimized(g)) else {
            if let Some(m) = t.moves.iter().rev().find(|m| !m.rapid) {
                run.at = m.p;
            }
            last_hold::note_cuts(&mut run.held, t, doc.job.thickness);
            out.push((i, t.clone()));
            i += 1;
            continue;
        };
        // The run of this group's toolpaths, then its tools in the order they first come.
        let mut end = i;
        while end < chosen.len() && chosen[end].group.as_deref() == Some(g.as_str()) {
            end += 1;
        }
        for kind in kinds_of(&chosen[i..end]) {
            if let Some(joined) = run.joined(&g, &kind) {
                let origin = chosen.iter().position(|c| std::ptr::eq(*c, kind[0])).unwrap_or(i);
                out.push((origin, joined));
            }
        }
        i = end;
    }
    out
}

/// A group's toolpaths sorted by kind (same cutter and rates), each kind in the order it first comes.
fn kinds_of<'a>(run: &[&'a Toolpath]) -> Vec<Vec<&'a Toolpath>> {
    let mut kinds: Vec<Vec<&Toolpath>> = Vec::new();
    for t in run {
        match kinds.iter_mut().find(|k| same_run(k[0], t)) {
            Some(k) => k.push(t),
            None => kinds.push(vec![t]),
        }
    }
    kinds
}

impl Run<'_> {
    /// The toolpaths of one kind in group `g` as one toolpath, from where the tool is; None when
    /// they cut nothing.
    fn joined(&mut self, g: &str, kind: &[&Toolpath]) -> Option<Toolpath> {
        let first = kind[0];
        let lists: Vec<&[burin_cam::toolpath::Move]> = kind.iter().map(|t| t.moves.as_slice()).collect();
        if lists.iter().all(|m| burin_cam::toolpath::cuts_of(m, 0).is_empty()) {
            return None;
        }
        // Part by part: each part's cuts in the list's order (passes depth by depth), the
        // parts in the shortest way found, from where the tool before ended.
        let metric = first.op.tool.metric;
        let same_spot = if metric { burin_cam::toolpath::SAME_SPOT_MM } else { burin_cam::toolpath::SAME_SPOT_MM / 25.4 };
        let ops: Vec<&Op> = kind.iter().map(|t| &t.op).collect();
        let thickness = self.doc.job.thickness;
        let mut ordered = parts_in_order(&lists, &ops, thickness, self.at);
        end_where_held(&mut ordered, &ops, &mut self.held, thickness, xy(self.at));
        let moves = std::sync::Arc::new(burin_cam::toolpath::join_cuts(ordered.iter(), self.machine, same_spot));
        if let Some(m) = moves.iter().rev().find(|m| !m.rapid) {
            self.at = m.p;
        }
        let mut joined = first.clone();
        if kind.len() > 1 {
            // Named by its kind of cut when they share one, else by its tool.
            let one_kind = kind.iter().all(|t| t.op.kind == first.op.kind);
            joined.op.name = format!("{} - {}", g, if one_kind { first.op.kind.title().to_string() } else { first.op.tool.name.clone() });
        }
        joined.moves = moves.clone();
        joined.kept_moves = Some(moves);
        joined.kept_steps = None;
        Some(joined)
    }
}

/// A box seen from above: its lowest and highest corners.
type Box2 = ([f64; 2], [f64; 2]);

/// The cuts of one tool's toolpaths, part by part. A part is the cuts that overlap seen from above
/// (a pocket's passes, the holes and pockets inside an outline and the outline itself); its cuts go
/// in the order of the list, so a pocket listed before its outline is cut first, each pass before
/// the deeper one. The parts go in the shortest way found, starting from `from`, each cut started
/// where that makes the way shorter, unless the person chose where it starts (`ops`).
fn parts_in_order(lists: &[&[burin_cam::toolpath::Move]], ops: &[&Op], thickness: f64, from: [f64; 3]) -> Vec<burin_cam::toolpath::Cut> {
    let cuts: Vec<burin_cam::toolpath::Cut> = lists.iter().enumerate().flat_map(|(t, m)| burin_cam::toolpath::cuts_of(m, t)).collect();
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
    // A cut that frees a piece starts where the piece is held best, once the order is settled.
    let may_move = |op: &Op| start_may_move(op) && !burin_cam::toolpath::ends_where_held(op, thickness);
    let ways: Vec<Vec<Way>> = cuts.iter().map(|c| Way::all(c, may_move(ops[c.toolpath]), is_pocket(ops[c.toolpath]))).collect();
    shortest(&parts, &ways, xy(from))
        .into_iter()
        .map(|(i, way)| {
            ways[i][way].start.as_ref().map_or_else(|| cuts[i].clone(), |s| cuts[i].started(s, is_pocket(ops[cuts[i].toolpath])))
        })
        .collect()
}

/// Whether the cuts of this toolpath may start elsewhere: those of a pocket, or of an outline whose
/// start the person left to Burin.
fn start_may_move(op: &Op) -> bool {
    let free = match op.kind {
        OpKind::Profile => op.start_at == StartAt::Optimize && !op.start_mid_span && op.overcut == 0.0,
        OpKind::Pocket => !matches!(op.start_at, StartAt::Near(_)),
        _ => false,
    };
    free && !op.merged && !op.ramp && !op.lead && !op.tabs
}

fn is_pocket(op: &Op) -> bool {
    op.kind == OpKind::Pocket
}

/// Each cut's box seen from above.
fn boxes_from_above(cuts: &[burin_cam::toolpath::Cut]) -> Vec<Box2> {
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
                let (ra, rb) = (set_root(&mut root, a), set_root(&mut root, b));
                if ra != rb {
                    root[ra.max(rb)] = ra.min(rb);
                }
            }
        }
    }
    let mut parts: Vec<Vec<usize>> = Vec::new();
    let mut part_of: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    for i in 0..boxes.len() {
        let r = set_root(&mut root, i);
        let k = *part_of.entry(r).or_insert_with(|| {
            parts.push(Vec::new());
            parts.len() - 1
        });
        parts[k].push(i);
    }
    parts
}

fn xy(p: [f64; 3]) -> [f64; 2] {
    [p[0], p[1]]
}

/// Toolpaths whose cuts can go together in one run of the machine, whatever kind of cut they are:
/// the same cutter and the same rates.
fn same_run(a: &Toolpath, b: &Toolpath) -> bool {
    let (s, t) = (&a.op.tool, &b.op.tool);
    s.same_cutter(t)
        && (s.feed - t.feed).abs() < burin_geometry::geom::SAME
        && (s.plunge - t.plunge).abs() < burin_geometry::geom::SAME
        && (s.rpm - t.rpm).abs() < burin_geometry::geom::SAME
}
