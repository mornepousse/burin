//! Shapes and pictures of an imported file, changed when its size is chosen again after the import.

use crate::Doc;
use burin_geometry::geom::{self, Path, P};
use std::collections::{HashMap, HashSet};

impl Doc {
    /// The box round these shapes; none when none of them is left.
    pub fn box_of_shapes(&self, shapes: &[u64]) -> Option<(P, P)> {
        let ids: HashSet<u64> = shapes.iter().copied().collect();
        geom::bbox(self.vectors.iter().filter(|v| ids.contains(&v.id())).flat_map(|v| v.paths.iter()))
    }

    /// These shapes and pictures (by their file) grown or shrunk `k` times about `about`. The
    /// shapes are no longer what they were drawn as.
    pub fn scale_shapes_and_pictures(&mut self, shapes: &[u64], pictures: &[String], about: P, k: f64) {
        let larger = |p: P| [about[0] + (p[0] - about[0]) * k, about[1] + (p[1] - about[1]) * k];
        for v in self.vectors.iter_mut().filter(|v| shapes.contains(&v.id())) {
            for p in v.paths.iter_mut().flat_map(|path| path.pts.iter_mut()) {
                *p = larger(*p);
            }
            v.forget_drawn_as();
        }
        for b in self.bitmaps.iter_mut().filter(|b| pictures.contains(&b.file)) {
            b.at = larger(b.at);
            b.width *= k;
        }
    }

    /// These shapes, read from a file as `before`, take the lines it gives read another way
    /// (`after`, in the same order). One moved since stays moved by as much.
    pub fn read_again(&mut self, shapes: &[u64], before: &[Vec<Path>], after: &[Vec<Path>]) {
        let places: HashMap<u64, usize> = shapes.iter().enumerate().map(|(k, id)| (*id, k)).collect();
        for v in &mut self.vectors {
            let Some((was, new)) = places.get(&v.id()).and_then(|k| Some((before.get(*k)?, after.get(*k)?))) else { continue };
            // Moved since by as much as it is off where it was read.
            let moved = match (geom::bbox(v.paths.iter()), geom::bbox(was)) {
                (Some((now, _)), Some((read, _))) if !geom::same_place(now, read) => [now[0] - read[0], now[1] - read[1]],
                _ => [0.0, 0.0],
            };
            v.paths.clone_from(new);
            for p in v.paths.iter_mut().flat_map(|path| path.pts.iter_mut()) {
                *p = [p[0] + moved[0], p[1] + moved[1]];
            }
            v.forget_drawn_as();
        }
    }
}
