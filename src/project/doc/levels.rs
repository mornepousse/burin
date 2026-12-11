//! Components just made, put in the 3D model.

use super::Doc;

impl Doc {
    /// Components just made go on the level in use.
    pub fn put_on_levels(&mut self) {
        if self.levels.is_empty() {
            return;
        }
        let at = if self.levels.iter().any(|l| l.id == self.active_level) { self.active_level } else { self.levels[0].id };
        self.active_level = at;
        for c in self.components.iter_mut().filter(|c| c.level.is_none()) {
            c.level = Some(at);
        }
    }
}
