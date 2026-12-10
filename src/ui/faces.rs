//! The two faces of a job turned over: copying from one to the other, and 3D shapes that are on
//! one face only.

use crate::geom::P;
use crate::i18n::tr;
use crate::model3d::relief::{Component, Grid};
use crate::ui::app::{App, Doc};
use crate::ui::toolpaths::recalc::{Finish, Task};
use std::sync::Arc;

/// The model's heights for toolpaths being worked out: the face worked on's, and the other's when
/// some of the toolpaths are on it and it isn't the same.
#[derive(Default)]
pub(super) struct FaceModels {
    here: Option<Grid>,
    other: Option<Grid>,
    /// The toolpaths on the other face, by their place in the list.
    there: Vec<usize>,
}

impl FaceModels {
    pub(super) fn of(&self, at: usize) -> Option<&Grid> {
        if self.there.contains(&at) {
            self.other.as_ref()
        } else {
            self.here.as_ref()
        }
    }
}

impl Doc {
    /// Whether a component is part of the face worked on.
    pub(super) fn component_on_side(&self, c: &Component) -> bool {
        !self.job.two_sided || c.face.is_none_or(|f| f == self.active_face)
    }

    /// The model's heights on a face.
    pub(super) fn model_heights_on(&self, face: u8, points: usize) -> Option<Grid> {
        let j = &self.job;
        let elsewhere = |c: &Component| j.two_sided && c.face.is_some_and(|f| f != face);
        if !self.components.iter().any(elsewhere) {
            return crate::model3d::levels::compose(&self.components, &self.levels, j.width, j.height, points);
        }
        let mine: Vec<Component> = self.components.iter().filter(|c| !elsewhere(c)).cloned().collect();
        crate::model3d::levels::compose(&mine, &self.levels, j.width, j.height, points)
    }
}

impl App {
    /// What toolpaths need of the model, face by face.
    pub(super) fn face_models(&self, tasks: &[Task], finish: &Finish) -> FaceModels {
        let mut out = FaceModels { here: self.model.clone(), other: None, there: Vec::new() };
        let doc = &self.doc;
        let apart = doc.job.two_sided && doc.components.iter().any(|c| c.face.is_some());
        if apart && matches!(finish, Finish::All { .. }) {
            let on_other = |at: &usize| doc.toolpaths.get(*at).is_some_and(|t| t.face != doc.active_face);
            out.there = tasks.iter().map(|(at, _)| *at).filter(on_other).collect();
            if !out.there.is_empty() {
                out.other = doc.model_heights_on(1 - doc.active_face.min(1), doc.job.points());
            }
        }
        out
    }

    /// Copies the chosen shapes to the other face of a two-sided job, right through the material
    /// from where they are: seen from that side they are the other way round.
    pub(super) fn copy_to_other_face(&mut self) {
        if !self.doc.job.two_sided || self.selected.is_empty() {
            return;
        }
        self.checkpoint();
        let face = 1 - self.doc.active_face.min(1);
        let chosen: Vec<_> = self.chosen_vectors().cloned().collect();
        let count = chosen.len();
        let mut made = Vec::new();
        for mut v in chosen {
            v.each_mut(&mut |v| {
                v.id = self.doc.new_id();
                v.face = face;
                let before = v.paths.clone();
                v.carry_turn(&|p| self.through(p));
                for q in v.paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
                    *q = self.through(*q);
                }
                v.prim = v.prim.following(&before, &v.paths);
                (v.on_curve, v.dimension) = (None, None);
            });
            made.push(v.id);
            self.doc.vectors.push(v);
        }
        self.doc.sort_out_copied_pieces(&made);
        self.dirty = true;
        self.status =
            if face == 0 { tf!("{} shapes copied to the top face.", count) } else { tf!("{} shapes copied to the bottom face.", count) };
    }

    /// Copies a 3D shape to the other face, right through the material from where it is. Each of
    /// the two then is on its own face only.
    pub(super) fn copy_component_to_other_face(&mut self, i: usize) {
        if !self.doc.job.two_sided || i >= self.doc.components.len() {
            return;
        }
        self.checkpoint();
        let (w, h, across) = (self.doc.job.width, self.doc.job.height, self.doc.job.flip_around_y);
        let here = self.doc.active_face.min(1);
        let mut copy = self.doc.components[i].clone();
        mirror_component(&mut copy, across, if across { w } else { h });
        copy.face = Some(1 - here);
        self.doc.components[i].face = Some(here);
        self.status =
            if here == 1 { tf!("{} copied to the top face.", copy.name) } else { tf!("{} copied to the bottom face.", copy.name) };
        self.doc.components.push(copy);
        self.model_dirty = true;
        self.dirty = true;
    }

    /// Puts a 3D shape on the face worked on only, or on both.
    pub(super) fn put_component_on_face(&mut self, i: usize, only_here: bool) {
        self.checkpoint();
        let face = self.doc.active_face.min(1);
        if let Some(c) = self.doc.components.get_mut(i) {
            c.face = only_here.then_some(face);
        }
        self.model_dirty = true;
        self.dirty = true;
        self.status =
            if only_here { tr("This 3D shape is now on this face only.") } else { tr("This 3D shape is now on both faces.") }.into();
    }

    /// Where a place on one face of the job is on its other face.
    pub(super) fn through(&self, p: P) -> P {
        if self.doc.job.flip_around_y {
            [self.doc.job.width - p[0], p[1]]
        } else {
            [p[0], self.doc.job.height - p[1]]
        }
    }
}

/// Mirrors a component: across the job (left for right) or up and down, on a job this big.
fn mirror_component(c: &mut Component, across: bool, size: f64) {
    let k = if across { 0 } else { 1 };
    for q in c.paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
        q[k] = size - q[k];
    }
    if let Some(map) = &mut c.surface {
        let (w, h) = (map.w, map.h);
        let tall = map.width * h as f64 / w as f64;
        map.at[k] = size - map.at[k] - if across { map.width } else { tall };
        c.file = None;
        let from = |x: usize, y: usize| if across { y * w + (w - 1 - x) } else { (h - 1 - y) * w + x };
        map.data = Arc::new((0..w * h).map(|i| map.data[from(i % w, i / w)]).collect());
    }
    if let Some(s) = &mut c.shaping {
        let turned = |dir: f64| if across { 180.0 - dir } else { -dir };
        if let Some(t) = &mut s.tilt {
            t.dir = turned(t.dir);
        }
        if let Some(f) = &mut s.fade {
            f.dir = turned(f.dir);
        }
    }
}
