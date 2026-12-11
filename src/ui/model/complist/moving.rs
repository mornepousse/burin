//! Moving and copying components within the list.

use crate::i18n::tr;
use crate::model3d::levels;
use crate::ui::app::App;

impl App {
    /// Puts component `i`, or a copy of it, on a level, before another component or last.
    pub(super) fn put_component(&mut self, i: usize, before: Option<usize>, level: u64, copy: bool) {
        let Some(mut c) = self.work.doc.components.get(i).cloned() else { return };
        self.work.checkpoint();
        c.level = (!self.work.doc.levels.is_empty()).then_some(level);
        let mut to = before.unwrap_or(self.work.doc.components.len());
        if copy {
            c.name += tr(" copy");
        } else {
            self.work.doc.components.remove(i);
            to -= usize::from(to > i);
        }
        let to = to.min(self.work.doc.components.len());
        self.work.doc.components.insert(to, c);
        self.work.selection.component = Some(to);
        self.model_changed();
    }

    /// A copy of component `i`, just after it.
    pub(crate) fn copy_component(&mut self, i: usize) {
        let Some(c) = self.work.doc.components.get(i) else { return };
        let level = c.level.unwrap_or(0);
        self.put_component(i, Some(i + 1), level, true);
    }

    /// Moves the chosen component up or down, among those of its level.
    pub(super) fn move_component(&mut self, by: i32) {
        let Some(i) = self.work.selection.component.filter(|i| *i < self.work.doc.components.len()) else { return };
        let level = |i: usize| levels::level_of(&self.work.doc.components[i], &self.work.doc.levels);
        let beside = |j: &usize| level(*j) == level(i);
        let found = if by < 0 { (0..i).rev().find(beside) } else { (i + 1..self.work.doc.components.len()).find(beside) };
        let Some(j) = found else { return };
        self.work.checkpoint();
        self.work.doc.components.swap(i, j);
        self.work.selection.component = Some(j);
        self.model_changed();
    }
}
