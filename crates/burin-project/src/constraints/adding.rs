//! Adding rules to a drawing, and the drawing meeting them.

use super::{collapses, implied_by, is_implied, solve, square_rectangles, Constraint, Kind, Pins};
use crate::{Doc, Elem};

/// Adds rules for new shapes and lets the drawing meet them, everything else staying put.
/// False (and nothing changed) when they can't all be met.
pub(crate) fn add_rules_for(doc: &mut Doc, rules: Vec<Constraint>, shapes: &[u64]) -> bool {
    if rules.is_empty() {
        return true;
    }
    let mut trial = doc.clone();
    trial.constraints.extend(rules);
    let still: Vec<u64> = trial.vectors.iter().map(|v| v.id()).filter(|id| !shapes.contains(id)).collect();
    let pins = Pins { vectors: still, ..Pins::default() };
    if !solve(&mut trial, &pins) {
        return false;
    }
    *doc = trial;
    true
}

/// The project with one more rule, its value measured from the drawing as it stands, and the
/// drawing true to it; or why it can't have it.
pub fn with_rule(doc: &Doc, kind: Kind, items: &[Elem]) -> Result<Doc, String> {
    let value = kind.measure(doc, items);
    let at = items.first().and_then(|e| e.point_in(doc)).unwrap_or([0.0, 0.0]);
    let mut trial = doc.clone();
    let ids: Vec<u64> = items.iter().map(|e| e.vector()).collect();
    square_rectangles(&mut trial, &ids);
    let same = |c: &Constraint| c.kind == kind && c.items.len() == items.len() && c.items.iter().all(|e| items.contains(e));
    if doc.constraints.iter().any(same) {
        return Err(tf!("This {} rule is already there.", kind.name().to_lowercase()));
    }
    // Keeping a rectangle square may have just made this very rule.
    if !trial.constraints.iter().any(same) {
        let rule = Constraint {
            kind,
            items: items.to_owned(),
            value,
            at,
            place: [0.0, 0.0],
            formula: String::new(),
            driven: false,
            edges: Vec::new(),
        };
        if is_implied(&trial, &rule) {
            // A dimension the others already set is kept as a reference: shown, never driving.
            if kind.has_value() {
                trial.constraints.push(Constraint { driven: true, ..rule });
                return Ok(trial);
            }
            let by = implied_by(&trial, &rule);
            if by.is_empty() {
                return Err(tf!("No need for a {} rule: the others already make this true.", kind.name().to_lowercase()));
            }
            return Err(tf!("No need for a {} rule: {} already make this true.", kind.name().to_lowercase(), by.join(", ")));
        }
        let before = trial.clone();
        trial.constraints.push(rule);
        // The shapes picked first move to meet the one picked last, which stays where it is.
        let last = items.last().map(|e| e.vector());
        let moves_others = last.is_some_and(|l| items.iter().any(|e| e.vector() != l));
        let pinned = Pins { vectors: last.filter(|_| moves_others).into_iter().collect(), ..Pins::default() };
        let mut held = trial.clone();
        if moves_others && solve(&mut held, &pinned) && !collapses(&before, &held) {
            trial = held;
        } else if !solve(&mut trial, &Pins::default()) {
            return Err(tf!("A {} rule can't hold together with the rules already there.", kind.name().to_lowercase()));
        }
        if collapses(&before, &trial) {
            return Err(tf!("A {} rule here would shrink a line to nothing.", kind.name().to_lowercase()));
        }
    }
    Ok(trial)
}
