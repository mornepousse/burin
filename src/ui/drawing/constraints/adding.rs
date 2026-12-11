//! Adding rules to the drawing and taking them away.

use crate::project::constraints::{with_rule, Kind};
use crate::project::Elem;
use crate::ui::app::*;

impl App {
    /// Adds a rule, measuring its value from the drawing as it stands.
    pub(crate) fn add_constraint(&mut self, kind: Kind, items: Vec<Elem>) -> bool {
        match with_rule(&self.work.doc, kind, items) {
            Ok(doc) => {
                self.work.checkpoint();
                self.work.doc = doc;
                self.drawing.rules.note = None;
                self.work.notices.status = tf!("Added the {} rule.", kind.name().to_lowercase());
                true
            }
            Err(why) => {
                self.drawing.rules.note = Some(why.clone());
                self.work.notices.status = why;
                false
            }
        }
    }

    /// Removes one rule, in one step of undo.
    pub(crate) fn remove_rule(&mut self, i: usize) {
        if i < self.work.doc.constraints.len() {
            self.work.checkpoint();
            self.work.doc.constraints.remove(i);
            self.drawing.rules.failed_print = None;
            self.drawing.rules.selected = None;
            self.drawing.rules.hover = None;
            self.drawing.rules.note = None;
        }
    }
}
