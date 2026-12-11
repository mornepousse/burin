//! `Model`: the 3D model of a project on the face worked on.

use crate::model3d::levels::{self, ModelLevel};
use crate::model3d::relief::{self, Component, Grid};
use crate::project::{Job, Side};

/// The 3D model: the components it is made of, and the heights they make together.
#[derive(Clone, Copy)]
pub struct Model<'a> {
    pub(super) job: &'a Job,
    pub(super) components: &'a [Component],
    pub(super) levels: &'a [ModelLevel],
    pub(super) side: Side,
}

impl<'a> Model<'a> {
    /// The model as another face has it.
    pub fn on_face(self, face: u8) -> Model<'a> {
        Model { side: Side { face, ..self.side }, ..self }
    }

    /// The model's heights, as everything in it makes them; none without anything shown.
    pub fn heights(self, points: usize) -> Option<Grid> {
        let j = self.job;
        if self.components.iter().all(|c| self.side.has_component(c)) {
            return levels::compose(self.components, self.levels, j.width, j.height, points);
        }
        let mine: Vec<Component> = self.components.iter().filter(|c| self.side.has_component(c)).cloned().collect();
        levels::compose(&mine, self.levels, j.width, j.height, points)
    }

    /// Whether a component is part of the model: shown, on a level that's shown.
    pub fn has(self, c: &Component) -> bool {
        levels::is_shown(c, self.levels) && self.side.has_component(c)
    }

    /// The outlines of what is in the model.
    pub fn outlines(self) -> Vec<crate::geometry::geom::Path> {
        self.components.iter().filter(|c| self.has(c)).flat_map(|c| c.paths.iter().cloned()).collect()
    }

    /// The heights of component `i` alone, shown or not.
    pub fn component_heights(self, i: usize) -> Grid {
        let j = self.job;
        relief::component_height(&self.components[i], j.width, j.height, j.points())
    }

    /// The heights at the job's resolution, with the lowest and the highest point of what stands above nothing.
    pub fn range(self) -> Option<(Grid, f64, f64)> {
        let model = self.heights(self.job.points())?;
        let (lo, hi) = model.data.iter().filter(|h| **h > 0.0).fold((f32::MAX, 0.0f32), |(l, h), v| (l.min(*v), h.max(*v)));
        (hi > 0.0).then_some((model, lo as f64, hi as f64))
    }
}
