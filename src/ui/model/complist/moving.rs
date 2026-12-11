//! Moving and copying components within the list.

use crate::i18n::tr;
use crate::model3d::levels;
use crate::ui::app::{Model3d, Work};

impl Model3d {
    /// Puts component `i`, or a copy of it, on a level, before another component or last.
    pub(super) fn put_component(&mut self, work: &mut Work, i: usize, before: Option<usize>, level: u64, copy: bool) {
        let Some(mut c) = work.doc.components.get(i).cloned() else { return };
        work.checkpoint();
        c.level = (!work.doc.levels.is_empty()).then_some(level);
        let mut to = before.unwrap_or(work.doc.components.len());
        if copy {
            c.name += tr(" copy");
        } else {
            work.doc.components.remove(i);
            to -= usize::from(to > i);
        }
        let to = to.min(work.doc.components.len());
        work.doc.components.insert(to, c);
        work.selection.component = Some(to);
        self.model_changed(work);
    }

    /// A copy of component `i`, just after it.
    pub(crate) fn copy_component(&mut self, work: &mut Work, i: usize) {
        let Some(c) = work.doc.components.get(i) else { return };
        let level = c.level.unwrap_or(0);
        self.put_component(work, i, Some(i + 1), level, true);
    }

    /// Moves the chosen component up or down, among those of its level.
    pub(super) fn move_component(&mut self, work: &mut Work, by: i32) {
        let Some(i) = work.selection.component.filter(|i| *i < work.doc.components.len()) else { return };
        let level = |i: usize| levels::level_of(&work.doc.components[i], &work.doc.levels);
        let beside = |j: &usize| level(*j) == level(i);
        let found = if by < 0 { (0..i).rev().find(beside) } else { (i + 1..work.doc.components.len()).find(beside) };
        let Some(j) = found else { return };
        work.checkpoint();
        work.doc.components.swap(i, j);
        work.selection.component = Some(j);
        self.model_changed(work);
    }
}
