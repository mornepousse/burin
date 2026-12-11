//! Drawing constraints: rules between shapes that stay true while the drawing changes.
//!
//! Each rule nudges the points it involves towards being satisfied, and the rules are repeated
//! until all of them hold. Points being dragged, and points fixed in place, don't move.

use crate::ui::app::*;
use crate::ui::drawing::types::{Drag, Elem};
use solver::{definition, fingerprint, holds, solve, Pins};

mod adding;
mod after_edits;
mod body;
mod constraint;
mod dim_edit;
mod dim_parts;
mod dragging;
mod form;
mod kind;
mod measuring;
mod painting;
mod picking;
mod rules_state;
mod rules_window;
mod solver;
mod vars;
mod write_back;

#[cfg(test)]
mod tests;

pub(super) use body::round_shape;
pub use constraint::Constraint;
pub(crate) use dim_edit::DimEdit;
pub use kind::Kind;
pub(super) use kind::{relation_icon, RELATIONS};
pub(crate) use rules_state::RulesState;

// The tests ask for this one by its old path.
#[cfg(test)]
use body::arc_fit;

impl App {
    fn current_pins(&self) -> Pins {
        if let Some(e) = self.dim.anchor {
            return match e {
                Elem::Node { v, path, node } => Pins { node: Some((v, path, node)), ..Pins::default() },
                Elem::Seg { v, path, seg } => Pins { node: Some((v, path, seg)), ..Pins::default() },
                Elem::Centre { v } | Elem::Round { v } => Pins { vectors: vec![v], ..Pins::default() },
            };
        }
        match self.view2d.drag {
            Drag::Node { id, path, index, .. } => Pins { node: Some((id, path, index)), ..Pins::default() },
            _ => Pins { vectors: self.selected.clone(), ..Pins::default() },
        }
    }

    /// Keeps the drawing true to its rules after any change. Runs once per frame.
    pub(crate) fn maintain_constraints(&mut self) {
        if self.doc.constraints.is_empty() {
            self.rules.conflict = false;
            self.rules.defined.clear();
            self.rules.defined_print = None;
            return;
        }
        let before = self.doc.constraints.len();
        let doc = &self.doc;
        let kept: Vec<Constraint> = doc.constraints.iter().filter(|c| c.valid(doc)).cloned().collect();
        self.doc.constraints = kept;
        if self.doc.constraints.len() != before {
            let gone = before - self.doc.constraints.len();
            self.status = tn!(gone, "Removed {} rule whose shapes changed.", "Removed {} rules whose shapes changed.", gone);
        }
        let dragging = !matches!(self.view2d.drag, Drag::None);
        if !dragging {
            let print = fingerprint(&self.doc);
            if self.rules.defined_print != Some(print) {
                self.rules.defined_print = Some(print);
                self.rules.defined = definition(&self.doc);
            }
        }
        if holds(&self.doc) {
            self.rules.conflict = false;
        } else {
            let print = fingerprint(&self.doc);
            if self.rules.failed_print == Some(print) {
                return;
            }
            let pins = self.current_pins();
            self.dim.anchor = None;
            let solved = solve(&mut self.doc, &pins) || solve(&mut self.doc, &Pins::default());
            self.rules.conflict = !solved;
            if solved {
                self.rules.failed_print = None;
            } else {
                self.rules.failed_print = Some(print);
                self.status = crate::i18n::tr("The rules can't all be met. Undo the last change, or remove a rule.").into();
            }
        }
    }
}
