//! Drawing constraints: rules between shapes that stay true while the drawing changes.
//!
//! Each rule nudges the points it involves towards being satisfied, and the rules are repeated
//! until all of them hold. Points being dragged, and points fixed in place, don't move.

use crate::project::constraints::{definition, fingerprint, holds, solve, Constraint, Pins};
use crate::project::Elem;
use crate::ui::app::*;
use crate::ui::drawing::types::Drag;

mod adding;
mod after_edits;
mod dim_edit;
mod dim_parts;
mod dragging;
mod form;
mod painting;
mod picking;
mod relation_icon;
mod rules_state;
mod rules_window;

#[cfg(test)]
mod tests;

pub(crate) use dim_edit::DimEdit;
pub(super) use relation_icon::relation_icon;
pub(crate) use rules_state::RulesState;

impl App {
    fn current_pins(&self) -> Pins {
        if let Some(e) = self.drawing.dim.anchor {
            return match e {
                Elem::Node { v, path, node } => Pins { node: Some((v, path, node)), ..Pins::default() },
                Elem::Seg { v, path, seg } => Pins { node: Some((v, path, seg)), ..Pins::default() },
                Elem::Centre { v } | Elem::Round { v } => Pins { vectors: vec![v], ..Pins::default() },
            };
        }
        match self.drawing.view2d.drag {
            Drag::Node { id, path, index, .. } => Pins { node: Some((id, path, index)), ..Pins::default() },
            _ => Pins { vectors: self.work.selection.shapes.clone(), ..Pins::default() },
        }
    }

    /// Keeps the drawing true to its rules after any change. Runs once per frame.
    pub(crate) fn maintain_constraints(&mut self) {
        if self.work.doc.constraints.is_empty() {
            self.drawing.rules.conflict = false;
            self.drawing.rules.defined.clear();
            self.drawing.rules.defined_print = None;
            return;
        }
        let before = self.work.doc.constraints.len();
        let doc = &self.work.doc;
        let kept: Vec<Constraint> = doc.constraints.iter().filter(|c| c.valid(doc)).cloned().collect();
        self.work.doc.constraints = kept;
        if self.work.doc.constraints.len() != before {
            let gone = before - self.work.doc.constraints.len();
            self.work.notices.status = tn!(gone, "Removed {} rule whose shapes changed.", "Removed {} rules whose shapes changed.", gone);
        }
        let dragging = !matches!(self.drawing.view2d.drag, Drag::None);
        if !dragging {
            let print = fingerprint(&self.work.doc);
            if self.drawing.rules.defined_print != Some(print) {
                self.drawing.rules.defined_print = Some(print);
                self.drawing.rules.defined = definition(&self.work.doc);
            }
        }
        if holds(&self.work.doc) {
            self.drawing.rules.conflict = false;
        } else {
            let print = fingerprint(&self.work.doc);
            if self.drawing.rules.failed_print == Some(print) {
                return;
            }
            let pins = self.current_pins();
            self.drawing.dim.anchor = None;
            let solved = solve(&mut self.work.doc, &pins) || solve(&mut self.work.doc, &Pins::default());
            self.drawing.rules.conflict = !solved;
            if solved {
                self.drawing.rules.failed_print = None;
            } else {
                self.drawing.rules.failed_print = Some(print);
                self.work.notices.status = crate::i18n::tr("The rules can't all be met. Undo the last change, or remove a rule.").into();
            }
        }
    }
}
