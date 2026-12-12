//! The size of an imported drawing, chosen again after the import.

use super::import_notice::FileNotice;
use crate::geom::{self, Path, P};
use crate::import::pcbin;
use crate::project::{Doc, Units};
use crate::ui::app::*;
use crate::ui::files::import_notice::ImportNotice;

impl ImportNotice {
    /// Counts the numbers of an imported file another way, as if it had been read that way. What
    /// has been moved since stays where it was put.
    pub(super) fn choose_import_size(&mut self, work: &mut Work, file: usize, choice: usize) {
        let mut notice = std::mem::take(self);
        if let Some(file) = notice.file_mut(file) {
            work.checkpoint();
            work.doc.import_sizes.insert(file.number, choice);
            if file.drill.is_some() {
                read_drill_again(&mut work.doc, file, choice);
            } else {
                rescale_import(&mut work.doc, file, choice);
            }
        }
        *self = notice;
        work.model_dirty = true;
    }
}

/// The box round a file's shapes; none when none is left.
pub(super) fn imported_box(doc: &Doc, file: &FileNotice) -> Option<(P, P)> {
    doc.box_of_shapes(&file.shapes)
}

/// A drawing's shapes and pictures grow or shrink, about the job's corner.
fn rescale_import(doc: &mut Doc, file: &mut FileNotice, choice: usize) {
    let now = imported_box(doc, file).map(|b| b.0);
    let Some(doubt) = &mut file.doubt else { return };
    // Where its lowest corner would be had it not been moved.
    let mut first = doubt.clone();
    let since = 1.0 / first.take(file.first);
    let left = file.corner.map(|c| [c[0] * since, c[1] * since]);
    let about = now.filter(|n| !left.is_some_and(|l| geom::same_place(l, *n))).unwrap_or([0.0, 0.0]);
    let k = doubt.take(choice);
    doc.scale_shapes_and_pictures(&file.shapes, &file.pictures, about, k);
}

/// A drill file's holes go further apart or closer, as big as they were.
fn read_drill_again(doc: &mut Doc, file: &mut FileNotice, choice: usize) {
    let (Some(text), Some(doubt)) = (&file.drill, &mut file.doubt) else { return };
    let per_mm = if doc.job.units == Units::Mm { 1.0 } else { 1.0 / 25.4 };
    let holes = |choice: usize| -> Vec<Vec<Path>> {
        let board = pcbin::read_drill_again(&file.name, text, per_mm, choice);
        board.objects.into_iter().map(|o| o.1).collect()
    };
    let (before, after) = (holes(doubt.taken()), holes(choice));
    doubt.take(choice);
    doc.read_again(&file.shapes, &before, &after);
}
