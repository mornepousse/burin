//! Copy with variables: the window, which copies the selected shapes again and again in rows, each
//! copy worked out with its own values.

use super::selection_edit::groups::group_now;
use crate::i18n::tr;
use crate::project::series::var_copies::VarCopies;
use crate::project::Vector;
use crate::ui::app::*;

mod said;
mod var_copy_form;
mod window;

pub(crate) use var_copy_form::VarCopyForm;

impl ShapeWindows {
    pub(in crate::ui) fn open_var_copy(&mut self, work: &mut Work) {
        if work.selection.shapes.is_empty() {
            work.notices.status = tr("Select the shapes to copy first.").into();
            return;
        }
        // As Copies in a grid starts: 2 by 2, a quarter of the size between copies.
        let (w, h) = work.selected_bbox().map_or((10.0, 10.0), |(lo, hi)| (hi[0] - lo[0], hi[1] - lo[1]));
        let steps = work.doc.variables.iter().map(|v| (v.name.clone(), 0.0)).collect();
        self.var_copy = Some(VarCopyForm {
            copies: VarCopies {
                rows: 2,
                cols: 2,
                dx: w * 0.25,
                dy: h * 0.25,
                use_offset: false,
                copy_left: false,
                copy_down: false,
                shift: [0.0, 0.0],
                group: false,
                steps,
                data: String::new(),
                titles: true,
                same_size: true,
                fill_original: false,
            },
            problem: None,
            below: 200.0,
            place: None,
        });
    }
}

impl App {
    /// Makes the copies, or says why it can't.
    pub(crate) fn make_var_copies(&mut self, f: &VarCopyForm) -> Result<usize, String> {
        let chosen: Vec<Vector> = self.work.chosen_vectors().cloned().collect();
        let copies = f.copies.prepare(&self.work.doc, chosen)?;
        self.work.checkpoint();
        let count = copies.count;
        let mut all: Vec<u64> = copies.chosen.iter().map(|v| v.id()).collect();
        let new_ids = match copies.add_to(&mut self.work.doc) {
            Ok(ids) => ids,
            Err(why) => {
                self.do_undo();
                return Err(why);
            }
        };
        if f.copies.group {
            // As Copies in a grid: the shapes copied and the copies, one group.
            all.extend(new_ids.iter().copied());
            self.drawing.rules.keep(&mut self.work, |work| group_now(work, &all));
        } else if !new_ids.is_empty() {
            self.work.selection.shapes = new_ids;
        }
        self.work.dirty = true;
        if f.copies.fill_original {
            self.machining.note_changed_shapes(&mut self.work, &self.drawing);
        }
        self.work.notices.status = tn!(count, "{} copy made.", "{} copies made.", count);
        Ok(count)
    }
}
