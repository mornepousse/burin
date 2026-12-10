//! Adding rules to the drawing and taking them away.

use super::constraint::Constraint;
use super::kind::Kind;
use super::solver::{collapses, is_implied, solve, square_rectangles, Pins};
use crate::ui::app::*;
use crate::ui::drawing::types::Elem;

impl App {
    /// Adds rules for new shapes and lets the drawing meet them, everything else staying put.
    /// False (and nothing changed) when they can't all be met.
    pub(in crate::ui::drawing) fn add_rules_for(&mut self, rules: Vec<Constraint>, shapes: &[u64]) -> bool {
        if rules.is_empty() {
            return true;
        }
        let mut trial = self.doc.clone();
        trial.constraints.extend(rules);
        let still: Vec<u64> = trial.vectors.iter().map(|v| v.id).filter(|id| !shapes.contains(id)).collect();
        let pins = Pins { vectors: still, ..Pins::default() };
        if !solve(&mut trial, &pins) {
            return false;
        }
        self.doc = trial;
        true
    }

    /// Adds a rule, measuring its value from the drawing as it stands.
    pub(crate) fn add_constraint(&mut self, kind: Kind, items: Vec<Elem>) -> bool {
        let value = self.measure(kind, &items);
        let at = items.first().and_then(|e| self.element_point(*e)).unwrap_or([0.0, 0.0]);
        let mut trial = self.doc.clone();
        let ids: Vec<u64> = items.iter().map(|e| e.vector()).collect();
        square_rectangles(&mut trial, &ids);
        let same = |c: &Constraint| c.kind == kind && c.items.len() == items.len() && c.items.iter().all(|e| items.contains(e));
        let refuse = |app: &mut App, why: String| {
            app.rules.note = Some(why.clone());
            app.status = why;
            false
        };
        if self.doc.constraints.iter().any(same) {
            return refuse(self, tf!("This {} rule is already there.", kind.name().to_lowercase()));
        }
        // Keeping a rectangle square may have just made this very rule.
        if !trial.constraints.iter().any(same) {
            let rule = Constraint { kind, items: items.clone(), value, at, place: [0.0, 0.0], formula: String::new() };
            if is_implied(&trial, &rule) {
                return refuse(self, tf!("No need for a {} rule: the others already make this true.", kind.name().to_lowercase()));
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
                return refuse(self, tf!("A {} rule can't hold together with the rules already there.", kind.name().to_lowercase()));
            }
            if collapses(&before, &trial) {
                return refuse(self, tf!("A {} rule here would shrink a line to nothing.", kind.name().to_lowercase()));
            }
        }
        self.checkpoint();
        self.doc = trial;
        self.rules.note = None;
        self.status = tf!("Added the {} rule.", kind.name().to_lowercase());
        true
    }

    /// Removes one rule, in one step of undo.
    pub(crate) fn remove_rule(&mut self, i: usize) {
        if i < self.doc.constraints.len() {
            self.checkpoint();
            self.doc.constraints.remove(i);
            self.rules.failed_print = None;
            self.rules.selected = None;
            self.rules.hover = None;
            self.rules.note = None;
        }
    }
}
