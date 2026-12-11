//! The 3D model of a project: what its components are part of, and the heights they make together.

use super::Doc;
use crate::model3d::levels;
use crate::model3d::relief::{Component, Grid};

impl Doc {
    /// Whether a component is part of the face worked on.
    pub fn component_on_side(&self, c: &Component) -> bool {
        !self.job.two_sided || c.face.is_none_or(|f| f == self.active_face)
    }

    /// The model's heights on a face.
    pub fn model_heights_on(&self, face: u8, points: usize) -> Option<Grid> {
        let j = &self.job;
        let elsewhere = |c: &Component| j.two_sided && c.face.is_some_and(|f| f != face);
        if !self.components.iter().any(elsewhere) {
            return levels::compose(&self.components, &self.levels, j.width, j.height, points);
        }
        let mine: Vec<Component> = self.components.iter().filter(|c| !elsewhere(c)).cloned().collect();
        levels::compose(&mine, &self.levels, j.width, j.height, points)
    }

    /// The model's heights, as everything in it makes them; none without anything shown.
    pub fn model_heights(&self, points: usize) -> Option<Grid> {
        self.model_heights_on(self.active_face, points)
    }

    /// Whether a component is part of the model: shown, on a level that's shown.
    pub fn is_in_model(&self, c: &Component) -> bool {
        levels::is_shown(c, &self.levels) && self.component_on_side(c)
    }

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
