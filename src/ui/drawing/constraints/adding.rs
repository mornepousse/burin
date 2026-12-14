//! Adding rules to the drawing and taking them away.

use super::RulesState;
use crate::project::constraints::{implied_by, with_rule, Kind};
use crate::project::Elem;
use crate::ui::app::*;

impl RulesState {
    /// Adds a rule, measuring its value from the drawing as it stands. Equal on more than two
    /// makes each equal to the first.
    pub(in crate::ui) fn add_constraint(&mut self, work: &mut Work, kind: Kind, items: &[Elem]) -> bool {
        if kind == Kind::Equal && items.len() > 2 {
            return self.add_equal_to_first(work, items);
        }
        match with_rule(&work.doc, kind, items) {
            Ok(doc) => {
                work.checkpoint();
                work.doc = doc;
                self.note = None;
                work.notices.status = match work.doc.constraints.last().filter(|c| c.driven) {
                    Some(reference) => {
                        let mut others = work.doc.clone();
                        others.constraints.pop();
                        let by = implied_by(&others, reference);
                        if by.is_empty() {
                            tf!(
                                "The other rules already set this {}: it is kept as a reference, in brackets, following the drawing.",
                                kind.name().to_lowercase()
                            )
                        } else {
                            tf!(
                                "{} already set this {}: it is kept as a reference, in brackets, following the drawing.",
                                by.join(", "),
                                kind.name().to_lowercase()
                            )
                        }
                    }
                    None => tf!("Added the {} rule.", kind.name().to_lowercase()),
                };
                true
            }
            Err(why) => {
                self.note = Some(why.clone());
                work.notices.status = why;
                false
            }
        }
    }

    /// Makes each of `items` equal to the first, in one step of undo; those already equal are left.
    fn add_equal_to_first(&mut self, work: &mut Work, items: &[Elem]) -> bool {
        let mut doc = work.doc.clone();
        let (mut made, mut why) = (0, None);
        for other in &items[1..] {
            match with_rule(&doc, Kind::Equal, &[items[0], *other]) {
                Ok(next) => {
                    doc = next;
                    made += 1;
                }
                Err(e) => why = Some(e),
            }
        }
        if made == 0 {
            let why = why.unwrap_or_default();
            self.note = Some(why.clone());
            work.notices.status = why;
            return false;
        }
        work.checkpoint();
        work.doc = doc;
        self.note = None;
        let n = made + 1;
        work.notices.status = match why {
            None => tn!(n, "{} shape made equal.", "{} shapes made equal to the first one picked.", n),
            Some(e) => tf!("{} shapes made equal to the first one picked; not all: {}", n, e),
        };
        true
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
