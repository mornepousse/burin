//! A group cut as one run: its toolpaths' cuts put in the order that travels least.

use crate::project::toolpaths::optimized;
use crate::project::Toolpath;
use crate::ui::app::*;
use std::hash::{Hash, Hasher};

impl App {
    pub(crate) fn set_group_optimized(&mut self, name: &str, on: bool) {
        if self.doc.group_optimized(name) == on {
            return;
        }
        self.checkpoint();
        if on {
            self.doc.optimized_groups.push(name.to_string());
        } else {
            self.doc.optimized_groups.retain(|g| g != name);
        }
        self.dirty = true;
    }

    /// The toolpaths going in the machine file with the optimised groups put in order: in each
    /// such group, the toolpaths of one kind (same cutter and rates) are cut together, the nearest
    /// part next, each part's cuts kept together in their order; each kind in the order it first
    /// comes in the group, starting where the one before ended. None when no group asks for it.
    pub(crate) fn optimized_for_output(&self, chosen: &[&Toolpath]) -> Option<Vec<Toolpath>> {
        self.optimized_with_origin(chosen).map(|list| list.into_iter().map(|(_, t)| t).collect())
    }

    /// The same, each with where its first toolpath is in `chosen`.
    pub(in crate::ui::toolpaths) fn optimized_with_origin(&self, chosen: &[&Toolpath]) -> Option<Vec<(usize, Toolpath)>> {
        if !chosen.iter().any(|t| t.group.as_deref().is_some_and(|g| self.doc.group_optimized(g))) {
            return None;
        }
        // Worked out once for the same toolpaths: windows ask again at every frame.
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for t in chosen {
            (std::sync::Arc::as_ptr(&t.moves) as usize, t.moves.len(), &t.group, &t.op.name).hash(&mut h);
        }
        self.doc.optimized_groups.hash(&mut h);
        let m = self.doc.machine_on_job();
        for v in [m.home()[0], m.home()[1], m.home()[2], m.safe_z()] {
            v.to_bits().hash(&mut h);
        }
        let key = h.finish();
        if let Some((k, list)) = self.tp_list.optimized.borrow().as_ref() {
            if *k == key {
                return Some(list.clone());
            }
        }
        let list = optimized(&self.doc, chosen);
        *self.tp_list.optimized.borrow_mut() = Some((key, list.clone()));
        Some(list)
    }
}
