//! The solver: repeats every rule's nudge until all hold, and the questions asked of it (does it hold, what can still move).

use super::body::{body_of, Body};
use super::constraint::Constraint;
use super::kind::Kind;
use super::vars::{build_vars, pull, Vars, CENTRE};
use super::write_back::write_back;
use crate::{Doc, Elem, Prim};
use burin_geometry::geom::{self, as_circle, Path};
use std::collections::HashMap;

/// Which points stay where they are during a solve.
#[derive(Clone, Debug, Default)]
pub struct Pins {
    pub vectors: Vec<u64>,
    pub node: Option<(u64, usize, usize)>,
    /// More points that stay put, for a line dragged by its middle.
    pub also: Vec<(u64, usize, usize)>,
}

/// Applies the rules to the drawing. False, with nothing changed, when they can't all hold.
pub fn solve(doc: &mut Doc, pins: &Pins) -> bool {
    let rules = driving(doc);
    if rules.is_empty() {
        refresh_references(doc);
        return true;
    }
    let tol = tolerance(doc);
    let mut x = build_vars(doc, &rules, pins, true);
    for _ in 0..1500 {
        if all_hold(&rules, &x, doc, tol) {
            write_back(doc, &x, &rules);
            refresh_references(doc);
            return true;
        }
        project_all(&rules, &mut x, doc);
    }
    false
}

/// For each shape under a rule: true when the rules leave it no freedom to move.
pub fn definition(doc: &Doc) -> HashMap<u64, bool> {
    let rules = &driving(doc);
    let mut out = HashMap::new();
    if rules.is_empty() {
        return out;
    }
    let base = build_vars(doc, rules, &Pins::default(), true);
    if base.pts.len() > 240 {
        return out;
    }
    let tol = tolerance(doc) * 2.0;
    let delta = doc.job.width().max(doc.job.height()) * 0.002;
    let settles = |mut x: Vars, check: &dyn Fn(&Vars) -> bool| -> bool {
        for _ in 0..500 {
            if all_hold(rules, &x, doc, tol) {
                return check(&x);
            }
            project_all(rules, &mut x, doc);
        }
        false
    };
    let can_move = |i: usize, axis: usize| -> bool {
        let mut x = base.clone();
        if x.free[i] == 0.0 {
            return false;
        }
        x.pts[i][axis] += delta;
        x.free[i] = 0.0;
        let want = x.pts[i][axis];
        settles(x, &|s: &Vars| (s.pts[i][axis] - want).abs() < delta * 0.25)
    };
    let radius_moves = |id: u64| -> bool {
        let mut x = base.clone();
        let (r, _) = x.radius[&id];
        x.radius.insert(id, (r + delta, 0.0));
        settles(x, &|s: &Vars| (s.radius[&id].0 - r - delta).abs() < delta * 0.25)
    };
    let mut free_by_vector: HashMap<u64, bool> = HashMap::new();
    for (key, &i) in &base.index {
        let moves = can_move(i, 0) || can_move(i, 1);
        let entry = free_by_vector.entry(key.0).or_insert(false);
        *entry = *entry || moves;
    }
    for id in base.radius.keys() {
        let moves = radius_moves(*id);
        let entry = free_by_vector.entry(*id).or_insert(false);
        *entry = *entry || moves;
    }
    for (id, free) in free_by_vector {
        out.insert(id, !free);
    }
    out
}

fn all_hold(rules: &[Constraint], x: &Vars, doc: &Doc, tol: f64) -> bool {
    let on_circle = x.arc_ends.iter().all(|(id, end)| {
        let c = x.pts[x.index[&(*id, CENTRE, 0)]];
        ((x.pts[*end][0] - c[0]).hypot(x.pts[*end][1] - c[1]) - x.radius[id].0).abs() <= tol
    });
    on_circle && rules.iter().all(|c| c.error(x, doc) <= tol)
}

fn project_all(rules: &[Constraint], x: &mut Vars, doc: &Doc) {
    for c in rules {
        c.project(x, doc);
    }
    for (id, end) in x.arc_ends.clone() {
        let c = x.index[&(id, CENTRE, 0)];
        let r = x.radius[&id].0;
        pull(x, end, c, r);
    }
}

/// A rectangle keeps its square corners once a rule holds on to it.
pub fn square_rectangles(doc: &mut Doc, ids: &[u64]) {
    let mut ids = ids.to_vec();
    ids.sort_unstable();
    ids.dedup();
    for id in ids {
        let is_rect = doc.vectors.iter().any(|v| {
            v.id() == id
                && matches!(v.paths.as_slice(), [only] if geom::is_rectangle(only))
                && matches!(v.prim().kind(), Prim::Rect { .. } | Prim::Free)
        });
        if is_rect
            && !doc
                .constraints
                .iter()
                .any(|c| matches!(c.kind, Kind::Horizontal | Kind::Vertical) && c.items.len() == 1 && c.items[0].vector() == id)
        {
            for (seg, k) in [(0, Kind::Horizontal), (1, Kind::Vertical), (2, Kind::Horizontal), (3, Kind::Vertical)] {
                doc.constraints.push(Constraint {
                    kind: k,
                    items: vec![Elem::Seg { v: id, path: 0, seg }],
                    value: 0.0,
                    at: [0.0, 0.0],
                    place: [0.0, 0.0],
                    formula: String::new(),
                    driven: false,
                    edges: Vec::new(),
                });
            }
        }
    }
}

/// Nudges every shape under a rule, each point differently, to see what the rules then restore.
fn jiggle(doc: &mut Doc, seed: f64) {
    let ids: Vec<u64> = doc.constraints.iter().flat_map(|c| c.items.iter().map(|e| e.vector())).collect();
    let size = doc.job.width().max(doc.job.height()) * 0.01;
    let wobble = |k: f64| (k * 12.9898 + seed * 78.233).sin() * size;
    for (n, v) in doc.vectors.iter_mut().filter(|v| ids.contains(&v.id())).enumerate() {
        let k = n as f64 + 1.0;
        let (dx, dy) = (wobble(k), wobble(k + 0.37));
        match body_of(v) {
            Body::Round => {
                let Some((c, r)) = as_circle(&v.paths[0]) else { continue };
                let (c, r) = ([c[0] + dx, c[1] + dy], r * (1.0 + 0.02 * (k + seed).sin()));
                v.paths = vec![Path::closed(geom::circle(c, r))];
                v.set_prim(Prim::Circle { c, r });
            }
            Body::Nodes => {
                for (i, q) in v.paths.iter_mut().flat_map(|p| p.pts.iter_mut()).enumerate() {
                    let j = k * 7.0 + i as f64 * 1.61;
                    *q = [q[0] + wobble(j), q[1] + wobble(j + 0.53)];
                }
                v.forget_drawn_as();
            }
            _ => {
                v.shift(dx, dy);
            }
        }
    }
}

fn this_rule_holds(doc: &Doc, rule: &Constraint) -> bool {
    let rules = std::slice::from_ref(rule);
    let x = build_vars(doc, rules, &Pins::default(), false);
    all_hold(rules, &x, doc, tolerance(doc) * 50.0)
}

/// Whether the rules already there make this one true anyway, wherever the shapes start from.
pub(crate) fn is_implied(doc: &Doc, rule: &Constraint) -> bool {
    if doc.constraints.iter().all(|c| c.driven) || !this_rule_holds(doc, rule) {
        return false;
    }
    // Only rules on these shapes can imply anything about them.
    if !rule.items.iter().all(|e| doc.constraints.iter().any(|c| c.items.iter().any(|o| o.vector() == e.vector()))) {
        return false;
    }
    [1.0, 2.7].iter().all(|seed| {
        let mut t = doc.clone();
        jiggle(&mut t, *seed);
        solve(&mut t, &Pins::default()) && this_rule_holds(&t, rule)
    })
}

/// Whether a change shrank a side of some shape down to nothing.
pub(crate) fn collapses(before: &Doc, after: &Doc) -> bool {
    let small = before.job.width().max(before.job.height()) * 1e-4;
    before.vectors.iter().any(|old| {
        let Some(new) = after.vectors.iter().find(|v| v.id() == old.id()) else { return false };
        old.paths.iter().zip(&new.paths).any(|(p, q)| {
            p.pts.len() == q.pts.len()
                && p.segments()
                    .zip(q.segments())
                    .any(|((a, b), (c, d))| (a[0] - b[0]).hypot(a[1] - b[1]) > small * 5.0 && (c[0] - d[0]).hypot(c[1] - d[1]) < small)
        })
    })
}

fn tolerance(doc: &Doc) -> f64 {
    doc.job.width().max(doc.job.height()) * 1e-6
}

pub fn holds(doc: &Doc) -> bool {
    let tol = tolerance(doc) * 2.0;
    let rules = driving(doc);
    let x = build_vars(doc, &rules, &Pins::default(), false);
    all_hold(&rules, &x, doc, tol)
}

/// The rules that move the drawing: all but the reference dimensions.
fn driving(doc: &Doc) -> Vec<Constraint> {
    doc.constraints.iter().filter(|c| !c.driven).cloned().collect()
}

/// The reference dimensions take the values the drawing has now.
pub fn refresh_references(doc: &mut Doc) {
    let now: Vec<(usize, f64)> = doc.constraints.iter().enumerate().filter(|(_, c)| c.driven).map(|(i, c)| (i, c.measured(doc))).collect();
    for (i, v) in now {
        doc.constraints[i].value = v;
    }
}

/// The rules that make `rule` true, as their names and what they tie: each one without which it
/// would no longer follow. Empty when no single one does (several would each be enough).
pub fn implied_by(doc: &Doc, rule: &Constraint) -> Vec<String> {
    let touches = |c: &Constraint| !c.driven && c.items.iter().any(|e| rule.items.iter().any(|r| r.vector() == e.vector()));
    let candidates: Vec<usize> = doc.constraints.iter().enumerate().filter(|(_, c)| touches(c)).map(|(i, _)| i).take(24).collect();
    candidates
        .into_iter()
        .filter(|&i| {
            let mut without = doc.clone();
            without.constraints.remove(i);
            !is_implied(&without, rule)
        })
        .map(|i| {
            let c = &doc.constraints[i];
            format!("{} ({})", c.kind.name(), c.targets(doc))
        })
        .collect()
}

pub fn fingerprint(doc: &Doc) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let mut eat = |v: f64| {
        h ^= v.to_bits();
        h = h.wrapping_mul(0x100_0000_01b3);
    };
    for c in &doc.constraints {
        eat(c.value);
        for v in c.items.iter().filter_map(|e| doc.vectors.iter().find(|v| v.id() == e.vector())) {
            for p in v.paths.iter().flat_map(|p| p.pts.iter()) {
                eat(p[0]);
                eat(p[1]);
            }
        }
    }
    h
}
