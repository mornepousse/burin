//! Drawing constraints: rules between shapes that stay true while the drawing changes.
//!
//! Each rule nudges the points it involves towards being satisfied, and the rules are repeated
//! until all of them hold. Points being dragged, and points fixed in place, don't move.

use super::canvas::View2dState;
use super::types::Drag;
use crate::project::constraints::{definition, fingerprint, holds, refresh_references, solve, Constraint, Pins};
use crate::project::Elem;
use crate::ui::app::*;

mod adding;
mod after_edits;
mod dim_edit;
pub(in crate::ui) mod dim_parts;
mod dragging;
mod form;
mod painting;
mod picking;
mod relation_icon;
mod rules_state;
mod rules_window;
mod sketch_pointer;

#[cfg(test)]
mod tests;

pub(crate) use dim_edit::DimEdit;
pub(in crate::ui) use painting::rule_chips;
pub(super) use relation_icon::relation_icon;
pub(crate) use rules_state::RulesState;

impl DimEdit {
    fn current_pins(&self, work: &Work, view2d: &View2dState) -> Pins {
        if let Some(e) = self.anchor {
            return match e {
                Elem::Node { v, path, node } => Pins { node: Some((v, path, node)), ..Pins::default() },
                Elem::Seg { v, path, seg } => Pins { node: Some((v, path, seg)), ..Pins::default() },
                Elem::Centre { v } | Elem::Round { v } => Pins { vectors: vec![v], ..Pins::default() },
                // The sheet never moves: nothing more to hold.
                Elem::SheetCorner { .. } | Elem::SheetEdge { .. } => Pins::default(),
            };
        }
        match view2d.drag {
            Drag::Node { id, path, index, .. } => Pins { node: Some((id, path, index)), ..Pins::default() },
            _ => Pins { vectors: work.selection.shapes.clone(), ..Pins::default() },
        }
    }
}

impl RulesState {
    /// Keeps the drawing true to its rules after any change. Runs once per frame.
    pub(in crate::ui) fn maintain_constraints(&mut self, work: &mut Work, view2d: &View2dState) {
        if work.doc.constraints.is_empty() {
            self.conflict = false;
            self.defined.clear();
            self.defined_print = None;
            return;
        }
        let before = work.doc.constraints.len();
        let doc = &work.doc;
        let kept: Vec<Constraint> = doc.constraints.iter().filter(|c| c.valid(doc)).cloned().collect();
        work.doc.constraints = kept;
        if work.doc.constraints.len() != before {
            let gone = before - work.doc.constraints.len();
            work.notices.status = tn!(gone, "Removed {} rule whose shapes changed.", "Removed {} rules whose shapes changed.", gone);
        }
        let dragging = !matches!(view2d.drag, Drag::None);
        if !dragging {
            let print = fingerprint(&work.doc);
            if self.defined_print != Some(print) {
                self.defined_print = Some(print);
                self.defined = definition(&work.doc);
            }
        }
        // While shapes are being turned, their rules wait: they turn with them when let go.
        if matches!(view2d.drag, Drag::Rotate { .. }) {
            return;
        }
        if holds(&work.doc) {
            self.conflict = false;
            // Nothing to solve, but the drawing may have moved under its reference dimensions.
            refresh_references(&mut work.doc);
        } else {
            let print = fingerprint(&work.doc);
            if self.failed_print == Some(print) {
                return;
            }
            let pins = self.dim.current_pins(work, view2d);
            self.dim.anchor = None;
            let solved = solve(&mut work.doc, &pins) || solve(&mut work.doc, &Pins::default());
            self.conflict = !solved;
            if solved {
                self.failed_print = None;
            } else {
                self.failed_print = Some(print);
                work.notices.status = crate::i18n::tr("The rules can't all be met. Undo the last change, or remove a rule.").into();
            }
        }
    }
}
