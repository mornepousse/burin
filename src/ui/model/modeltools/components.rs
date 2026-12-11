//! Components made from the model, from the carve preview or from a split, and their heights emptied or replaced.

use crate::geom::Path;
use crate::i18n::tr;
use crate::model3d::gridtools::{outline_of, split_parts, surface_from};
use crate::model3d::relief::{self, Combine, Component, Grid, Profile};
use crate::ui::app::{Model3d, Work};

impl Model3d {
    pub(crate) fn component_from_visible_model(&mut self, work: &mut Work) {
        self.refresh_model(work);
        let Some(model) = work.model.clone() else {
            work.notices.message = Some(tr("There must be one or more components visible to be able to create a copy.").into());
            return;
        };
        let (lo, hi) = model.data.iter().fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(*v), h.max(*v)));
        let Some((surface, top)) = surface_from(&model).filter(|_| lo < hi) else {
            work.notices.message = Some(tr("There must be one or more components visible to be able to create a copy.").into());
            return;
        };
        work.checkpoint();
        let paths = outline_of(&model);
        work.doc.components.push(Component {
            name: tr("Copy of Visible Model").into(),
            paths,
            profile: Profile::Flat,
            height: top,
            base: 0.0,
            combine: Combine::Add,
            visible: true,
            surface: Some(surface),
            whole: false,
            ..Default::default()
        });
        work.selection.component = Some(work.doc.components.len() - 1);
        work.model_dirty = true;
        work.dirty = true;
        work.notices.status = tr("Made a component from the visible model; the components it came from are still there.").into();
    }

    /// Add Zero Plane: a flat component at height 0 over the whole job,
    /// called "Zero Plane", combining by Add, so dishes subtracted after it go below zero.
    /// It goes first in the combine order, under everything, which is where it does its work.
    pub(crate) fn add_zero_plane(&mut self, work: &mut Work) {
        work.checkpoint();
        let (w, h) = (work.doc.job.width, work.doc.job.height);
        let paths = vec![Path::closed(vec![[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]])];
        let plane = Component {
            name: tr("Zero Plane").into(),
            paths,
            profile: Profile::Flat,
            height: 0.0,
            base: 0.0,
            combine: Combine::Add,
            visible: true,
            surface: None,
            whole: true,
            ..Default::default()
        };
        work.doc.components.insert(0, plane);
        work.selection.component = Some(0);
        work.model_dirty = true;
        self.carve.sim = None;
        work.notices.status = tr("Added a zero plane under the model: shapes subtracted from it now go below zero.").into();
    }

    /// Makes a component from the carve preview.
    pub(crate) fn component_from_preview(&self, work: &mut Work) -> bool {
        let Some(sim) = self.carve.sim.as_ref() else {
            work.notices.message = Some(tr("There's no toolpath preview yet. Preview a toolpath first.").into());
            return false;
        };
        let j = &work.doc.job;
        let model = work.doc.model().heights(j.points());
        let highest = model.as_ref().map_or(0.0, |m| m.max() as f64);
        // The model's height 0, as a depth below the material's top.
        let zero = work.doc.machine.model_top(j.thickness, highest) as f32;
        let g = &sim.grid;
        let mut out = g.clone();
        for iy in 0..g.ny {
            for ix in 0..g.nx {
                let k = iy * g.nx + ix;
                let surface = g.data[k];
                let empty_model = model.as_ref().is_none_or(|m| m.sample(ix as f64 * g.cell, iy as f64 * g.cell) <= 0.0);
                out.data[k] = if surface >= 0.0 && empty_model { 0.0 } else { (surface + zero).max(0.0) };
            }
        }
        let Some((surface, top)) = surface_from(&out) else {
            work.notices.message = Some(tr("The toolpath preview has nothing above the model's zero to make a component from.").into());
            return false;
        };
        work.checkpoint();
        work.doc.components.push(Component {
            name: tr("Toolpath Preview").into(),
            paths: outline_of(&out),
            profile: Profile::Flat,
            height: top,
            base: 0.0,
            combine: Combine::Add,
            visible: true,
            surface: Some(surface),
            whole: false,
            ..Default::default()
        });
        work.selection.component = Some(work.doc.components.len() - 1);
        work.model_dirty = true;
        work.dirty = true;
        work.notices.status = tr("Made a component from the toolpath preview.").into();
        true
    }
}

/// Splits the selected component in two with the one selected vector.
pub(crate) fn split_component(work: &mut Work) {
    let vectors: Vec<&crate::project::Vector> = work.chosen_vectors().collect();
    let Some(i) = work.selection.component.filter(|i| *i < work.doc.components.len() && vectors.len() == 1) else {
        work.notices.message = Some(tr("To split a component, select a single component and a single vector to split with. To split several components, bake them into one first.").into());
        return;
    };
    if !work.doc.components[i].visible {
        work.notices.message =
            Some(tr("The selected component is not visible. To work with a selected component it must be visible.").into());
        return;
    }
    let paths = vectors[0].paths.clone();
    let grid = work.doc.model().component_heights(i);
    let Some(parts) = split_parts(&grid, &paths) else {
        work.notices.message = Some(tr("The selected vector did not make two components. It must split the component into two separate areas, both holding some of its heights.").into());
        return;
    };
    let half = |side: bool| Grid {
        data: grid.data.iter().zip(&parts).map(|(h, p)| if *p == Some(side) { *h } else { 0.0 }).collect(),
        ..grid.clone()
    };
    let (first, second) = (half(true), half(false));
    work.checkpoint();
    let mut other = work.doc.components[i].clone();
    other.name = tf!("{} (2)", other.name);
    replace_heights(work, i, &first);
    if let Some((surface, top)) = surface_from(&second) {
        other.paths = outline_of(&second);
        other.surface = Some(surface);
        other.file = None;
        other.height = top;
        other.base = 0.0;
        other.profile = Profile::Flat;
        other.shaping = None;
        work.doc.components.insert(i + 1, other);
    }
    work.selection.component = Some(i);
    work.notices.status = tr("Split the component in two along the vector.").into();
}

pub(crate) fn boundary_around_component(work: &mut Work) {
    let Some(i) = work.selection.component.filter(|i| *i < work.doc.components.len()) else {
        work.notices.message = Some(tr("There are no selected components. Select the component to outline first.").into());
        return;
    };
    let paths = outline_of(&work.doc.model().component_heights(i));
    if paths.is_empty() {
        work.notices.status = tr("This component has nothing to outline.").into();
        return;
    }
    work.checkpoint();
    let id = work.doc.add_vector(paths, crate::project::Prim::Free);
    work.selection.shapes = vec![id];
    work.dirty = true;
    work.notices.status = tr("Added the outline of the component.").into();
}

/// Empties the selected component inside, or outside, the selected closed shapes.
pub(crate) fn reset_component(work: &mut Work, inside: bool) {
    let shapes: Vec<Path> = work.chosen_vectors().flat_map(|v| v.paths.iter().cloned()).filter(|p| p.closed).collect();
    let Some(i) = work.selection.component.filter(|i| *i < work.doc.components.len() && !shapes.is_empty()) else {
        work.notices.message = Some(tr("Select a component and at least one closed shape to trim it with.").into());
        return;
    };
    let mut grid = work.doc.model().component_heights(i);
    let mask = relief::raster_mask(&shapes, grid.nx, grid.ny, grid.cell);
    for (h, m) in grid.data.iter_mut().zip(mask) {
        if m == inside {
            *h = 0.0;
        }
    }
    work.checkpoint();
    replace_heights(work, i, &grid);
}

/// Puts a component's new heights back, as a grid of its own.
pub(crate) fn replace_heights(work: &mut Work, i: usize, grid: &Grid) {
    let c = &mut work.doc.components[i];
    match surface_from(grid) {
        Some((surface, top)) => {
            c.surface = Some(surface);
            c.file = None;
            c.height = top;
            c.base = 0.0;
            c.profile = Profile::Flat;
            c.shaping = None;
            c.paths = outline_of(grid);
        }
        None => {
            work.doc.components.remove(i);
            work.selection.component = None;
        }
    }
    work.model_dirty = true;
    work.dirty = true;
}

/// Bakes the selected component: its shape, base and height become heights of its own, which
/// later changes then work on (this version bakes one component).
pub(crate) fn bake_component(work: &mut Work) {
    let Some(i) = work.selection.component.filter(|i| *i < work.doc.components.len()) else {
        work.notices.message = Some(tr("Select the component to bake first.").into());
        return;
    };
    let grid = work.doc.model().component_heights(i);
    work.checkpoint();
    replace_heights(work, i, &grid);
    work.notices.status = tr("The component's shape and heights are baked into it.").into();
}
