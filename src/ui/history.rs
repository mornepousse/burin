//! What undo and redo keep: the project as it was at each step. A step holds only what differs
//! from the one before it: the shapes (and the copies toolpaths have of them) that didn't change
//! are shared, so a big drawing doesn't weigh sixty times its size.

use crate::geom::Path;
use crate::ui::app::{Doc, Vector};
use std::collections::HashMap;
use std::sync::Arc;

/// The most steps kept.
const MOST_STEPS: usize = 60;

/// The project at one step.
pub(super) struct Step {
    /// All of it but its shapes and those of its toolpaths, which are below.
    rest: Doc,
    pub vectors: Vec<Arc<Vector>>,
    /// Each toolpath's shapes.
    cuts: Vec<Arc<Vec<Path>>>,
}

impl Step {
    /// Keeps `doc`, sharing what is the same as in `near`.
    fn of(doc: &mut Doc, near: Option<&Step>) -> Step {
        let vectors = share_shapes(&doc.vectors, near.map_or(&[], |s| s.vectors.as_slice()));
        let cuts = share_cuts(doc, near);
        // Everything else is small: copied with the shapes set aside, so they aren't copied too.
        let shapes = std::mem::take(&mut doc.vectors);
        let paths: Vec<Vec<Path>> = doc.toolpaths.iter_mut().map(|t| std::mem::take(&mut t.op.paths)).collect();
        let rest = doc.clone();
        doc.vectors = shapes;
        for (t, p) in doc.toolpaths.iter_mut().zip(paths) {
            t.op.paths = p;
        }
        Step { rest, vectors, cuts }
    }

    /// The project again.
    fn into_doc(self) -> Doc {
        let mut doc = self.rest;
        doc.vectors = self.vectors.into_iter().map(Arc::unwrap_or_clone).collect();
        for (t, p) in doc.toolpaths.iter_mut().zip(self.cuts) {
            t.op.paths = Arc::unwrap_or_clone(p);
        }
        doc
    }
}

/// The steps that can be undone, or redone, the latest last.
#[derive(Default)]
pub(super) struct History(Vec<Step>);

impl History {
    pub(super) fn keep(&mut self, doc: &mut Doc) {
        let step = Step::of(doc, self.0.last());
        self.push(step);
    }

    fn push(&mut self, step: Step) {
        self.0.push(step);
        if self.0.len() > MOST_STEPS {
            self.0.remove(0);
        }
    }

    /// Takes the latest step back, keeping `now` in `other` so it can be returned to.
    pub(super) fn back(&mut self, now: &mut Doc, other: &mut History) -> bool {
        let Some(step) = self.0.pop() else { return false };
        other.push(Step::of(now, Some(&step)));
        *now = step.into_doc();
        true
    }

    pub(super) fn last(&self) -> Option<&Step> {
        self.0.last()
    }

    pub(super) fn drop_last(&mut self) {
        self.0.pop();
    }

    pub(super) fn truncate(&mut self, steps: usize) {
        self.0.truncate(steps);
    }

    pub(super) fn clear(&mut self) {
        self.0.clear();
    }

    pub(super) fn len(&self) -> usize {
        self.0.len()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Each shape, the one kept already when it's the same.
fn share_shapes(now: &[Vector], kept: &[Arc<Vector>]) -> Vec<Arc<Vector>> {
    // Looked for at the same place in the list, else by its id.
    let mut places: Option<HashMap<u64, usize>> = None;
    now.iter()
        .enumerate()
        .map(|(i, v)| {
            let at = if kept.get(i).is_some_and(|o| o.id == v.id) {
                Some(i)
            } else {
                places.get_or_insert_with(|| kept.iter().enumerate().map(|(k, o)| (o.id, k)).collect()).get(&v.id).copied()
            };
            at.map(|k| &kept[k]).filter(|o| ***o == *v).cloned().unwrap_or_else(|| Arc::new(v.clone()))
        })
        .collect()
}

fn share_cuts(doc: &Doc, near: Option<&Step>) -> Vec<Arc<Vec<Path>>> {
    let kept: &[Arc<Vec<Path>>] = near.map_or(&[], |s| s.cuts.as_slice());
    doc.toolpaths
        .iter()
        .map(|t| {
            let same = kept.iter().find(|k| k.len() == t.op.paths.len() && ***k == t.op.paths);
            same.cloned().unwrap_or_else(|| Arc::new(t.op.paths.clone()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom;
    use crate::ui::app::Prim;

    fn square(doc: &mut Doc, x: f64) -> u64 {
        doc.add_vector(vec![Path::closed(geom::rect([x, 1.0], 1.0, 1.0, 0.0))], Prim::Free)
    }

    fn text(doc: &Doc) -> String {
        serde_json::to_string(doc).unwrap()
    }

    #[test]
    fn going_back_and_forth_brings_every_state_again() {
        let (mut undo, mut redo, mut doc) = (History::default(), History::default(), Doc::default());
        let mut states = vec![text(&doc)];
        for k in 0..6 {
            undo.keep(&mut doc);
            match k {
                // Shapes added, moved, taken out, put in another order.
                0..=2 => drop(square(&mut doc, k as f64 * 2.0)),
                3 => doc.vectors[1].paths[0].pts[0][0] += 0.5,
                4 => drop(doc.vectors.remove(0)),
                _ => doc.vectors.reverse(),
            }
            states.push(text(&doc));
        }
        for want in states.iter().rev().skip(1) {
            assert!(undo.back(&mut doc, &mut redo));
            assert_eq!(&text(&doc), want);
        }
        assert!(!undo.back(&mut doc, &mut redo));
        for want in states.iter().skip(1) {
            assert!(redo.back(&mut doc, &mut undo));
            assert_eq!(&text(&doc), want);
        }
    }

    #[test]
    fn shapes_that_did_not_change_are_kept_once() {
        let (mut undo, mut doc) = (History::default(), Doc::default());
        let ids: Vec<u64> = (0..4).map(|k| square(&mut doc, k as f64 * 2.0)).collect();
        undo.keep(&mut doc);
        doc.vectors[2].paths[0].pts[0][0] += 0.5;
        doc.vectors.remove(0);
        undo.keep(&mut doc);
        let shared = |id: u64| {
            let found = |s: &Step| s.vectors.iter().find(|v| v.id == id).cloned().unwrap();
            Arc::ptr_eq(&found(&undo.0[0]), &found(&undo.0[1]))
        };
        assert!(shared(ids[1]) && shared(ids[3]), "the same shape, kept once");
        assert!(!shared(ids[2]), "the one moved is kept as it was and as it is");
    }

    #[test]
    fn only_so_many_steps_are_kept() {
        let (mut undo, mut doc) = (History::default(), Doc::default());
        for _ in 0..MOST_STEPS + 5 {
            undo.keep(&mut doc);
        }
        assert_eq!(undo.len(), MOST_STEPS);
    }
}
