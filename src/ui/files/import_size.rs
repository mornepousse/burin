//! The size of an imported drawing, chosen again after the import.

use super::import_notice::FileNotice;
use crate::geom::{self, Path, P};
use crate::import::pcbin;
use crate::project::{Prim, Units};
use crate::ui::app::*;
use std::collections::HashMap;

impl App {
    /// The box round a file's shapes; none when none is left.
    pub(super) fn imported_box(&self, file: &FileNotice) -> Option<(P, P)> {
        let ids: std::collections::HashSet<u64> = file.shapes.iter().copied().collect();
        let own = self.work.doc.vectors.iter().filter(|v| ids.contains(&v.id));
        geom::bbox(own.flat_map(|v| v.paths.iter()))
    }

    /// Counts the numbers of an imported file another way, as if it had been read that way. What
    /// has been moved since stays where it was put.
    pub(super) fn choose_import_size(&mut self, file: usize, choice: usize) {
        let mut notice = std::mem::take(&mut self.files.import_notice);
        if let Some(file) = notice.file_mut(file) {
            self.work.checkpoint();
            self.work.doc.import_sizes.insert(file.number, choice);
            if file.drill.is_some() {
                self.read_drill_again(file, choice);
            } else {
                self.rescale_import(file, choice);
            }
        }
        self.files.import_notice = notice;
        self.work.model_dirty = true;
    }

    /// A drawing's shapes and pictures grow or shrink, about the job's corner.
    fn rescale_import(&mut self, file: &mut FileNotice, choice: usize) {
        let now = self.imported_box(file).map(|b| b.0);
        let Some(doubt) = &mut file.doubt else { return };
        // Where its lowest corner would be had it not been moved.
        let mut first = doubt.clone();
        let since = 1.0 / first.take(file.first);
        let left = file.corner.map(|c| [c[0] * since, c[1] * since]);
        let about = now.filter(|n| !left.is_some_and(|l| near(l, *n))).unwrap_or([0.0, 0.0]);
        let k = doubt.take(choice);
        let larger = |p: P| [about[0] + (p[0] - about[0]) * k, about[1] + (p[1] - about[1]) * k];
        for v in self.work.doc.vectors.iter_mut().filter(|v| file.shapes.contains(&v.id)) {
            for p in v.paths.iter_mut().flat_map(|path| path.pts.iter_mut()) {
                *p = larger(*p);
            }
            v.prim = Prim::Free;
        }
        for b in self.work.doc.bitmaps.iter_mut().filter(|b| file.pictures.contains(&b.file)) {
            b.at = larger(b.at);
            b.width *= k;
        }
    }

    /// A drill file's holes go further apart or closer, as big as they were.
    fn read_drill_again(&mut self, file: &mut FileNotice, choice: usize) {
        let (Some(text), Some(doubt)) = (&file.drill, &mut file.doubt) else { return };
        let per_mm = if self.work.doc.job.units == Units::Mm { 1.0 } else { 1.0 / 25.4 };
        let holes = |choice: usize| -> Vec<Vec<Path>> {
            let board = pcbin::read_drill_again(&file.name, text, per_mm, choice);
            board.objects.into_iter().map(|o| o.1).collect()
        };
        let (before, after) = (holes(doubt.taken()), holes(choice));
        doubt.take(choice);
        let places: HashMap<u64, usize> = file.shapes.iter().enumerate().map(|(k, id)| (*id, k)).collect();
        for v in &mut self.work.doc.vectors {
            let Some((was, new)) = places.get(&v.id).and_then(|k| Some((before.get(*k)?, after.get(*k)?))) else { continue };
            // Moved since by as much as it is off where it was read.
            let moved = match (geom::bbox(v.paths.iter()), geom::bbox(was)) {
                (Some((now, _)), Some((read, _))) if !near(now, read) => [now[0] - read[0], now[1] - read[1]],
                _ => [0.0, 0.0],
            };
            v.paths = new.clone();
            for p in v.paths.iter_mut().flat_map(|path| path.pts.iter_mut()) {
                *p = [p[0] + moved[0], p[1] + moved[1]];
            }
            v.prim = Prim::Free;
        }
    }
}

/// Whether two places are the same, to a hair.
fn near(a: P, b: P) -> bool {
    (a[0] - b[0]).abs() < geom::NEAR && (a[1] - b[1]).abs() < geom::NEAR
}
