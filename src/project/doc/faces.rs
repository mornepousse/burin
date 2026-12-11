//! The two faces of a job turned over: copying from one to the other.

use super::Doc;
use crate::geometry::geom::P;
use crate::model3d::relief::Component;
use std::collections::HashSet;
use std::sync::Arc;

impl Doc {
    /// Where a place on one face of the job is on its other face.
    pub fn through(&self, p: P) -> P {
        if self.job.flip_around_y {
            [self.job.width - p[0], p[1]]
        } else {
            [p[0], self.job.height - p[1]]
        }
    }

    /// Copies these shapes to the other face, right through the material from where they are: seen
    /// from that side they are the other way round.
    pub fn copy_to_other_face(&mut self, ids: &[u64]) {
        let face = 1 - self.active_face.min(1);
        let ids: HashSet<u64> = ids.iter().copied().collect();
        let chosen: Vec<_> = self.vectors.iter().filter(|v| ids.contains(&v.id)).cloned().collect();
        let mut made = Vec::new();
        for mut v in chosen {
            v.each_mut(&mut |v| {
                v.id = self.new_id();
                v.face = face;
                v.place(&|p| self.through(p));
                (v.on_curve, v.dimension) = (None, None);
            });
            made.push(v.id);
            self.vectors.push(v);
        }
        self.sort_out_copied_pieces(&made);
    }

    /// Copies a 3D shape to the other face, right through the material from where it is. Each of
    /// the two then is on its own face only. The shape's name.
    pub fn copy_component_to_other_face(&mut self, i: usize) -> String {
        let (w, h, across) = (self.job.width, self.job.height, self.job.flip_around_y);
        let here = self.active_face.min(1);
        let mut copy = self.components[i].clone();
        mirror_component(&mut copy, across, if across { w } else { h });
        copy.face = Some(1 - here);
        self.components[i].face = Some(here);
        let name = copy.name.clone();
        self.components.push(copy);
        name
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
