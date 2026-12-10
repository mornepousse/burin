//! Moving and copying components within the list.

use crate::i18n::tr;
use crate::model3d::levels;
use crate::ui::app::App;

impl App {
    /// Puts component `i`, or a copy of it, on a level, before another component or last.
    pub(super) fn put_component(&mut self, i: usize, before: Option<usize>, level: u64, copy: bool) {
        let Some(mut c) = self.doc.components.get(i).cloned() else { return };
        self.checkpoint();
        c.level = (!self.doc.levels.is_empty()).then_some(level);
        let mut to = before.unwrap_or(self.doc.components.len());
        if copy {
            c.name += tr(" copy");
        } else {
            self.doc.components.remove(i);
            to -= usize::from(to > i);
        }
        let to = to.min(self.doc.components.len());
        self.doc.components.insert(to, c);
        self.selected_comp = Some(to);
        self.model_changed();
    }

    /// A copy of component `i`, just after it.
    pub(crate) fn copy_component(&mut self, i: usize) {
        let Some(c) = self.doc.components.get(i) else { return };
        let level = c.level.unwrap_or(0);
        self.put_component(i, Some(i + 1), level, true);
    }

    /// Moves the chosen component up or down, among those of its level.
    pub(super) fn move_component(&mut self, by: i32) {
        let Some(i) = self.selected_comp.filter(|i| *i < self.doc.components.len()) else { return };
        let level = |i: usize| levels::level_of(&self.doc.components[i], &self.doc.levels);
        let beside = |j: &usize| level(*j) == level(i);
        let found = if by < 0 { (0..i).rev().find(beside) } else { (i + 1..self.doc.components.len()).find(beside) };
        let Some(j) = found else { return };
        self.checkpoint();
        self.doc.components.swap(i, j);
        self.selected_comp = Some(j);
        self.model_changed();
    }
}
