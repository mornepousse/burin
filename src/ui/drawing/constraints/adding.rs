//! Adding rules to the drawing and taking them away.

use super::RulesState;
use crate::project::constraints::{with_rule, Kind};
use crate::project::Elem;
use crate::ui::app::*;

impl RulesState {
    /// Adds a rule, measuring its value from the drawing as it stands.
    pub(in crate::ui) fn add_constraint(&mut self, work: &mut Work, kind: Kind, items: Vec<Elem>) -> bool {
        match with_rule(&work.doc, kind, items) {
            Ok(doc) => {
                work.checkpoint();
                work.doc = doc;
                self.note = None;
                work.notices.status = tf!("Added the {} rule.", kind.name().to_lowercase());
                true
            }
            Err(why) => {
                self.note = Some(why.clone());
                work.notices.status = why;
                false
            }
        }
    }

    /// Removes one rule, in one step of undo.
    pub(in crate::ui) fn remove_rule(&mut self, work: &mut Work, i: usize) {
        if i < work.doc.constraints.len() {
            work.checkpoint();
            work.doc.constraints.remove(i);
            self.failed_print = None;
            self.selected = None;
            self.hover = None;
            self.note = None;
        }
    }
}
