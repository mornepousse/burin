//! Plates from data: the selected design laid out again and again on the material, in rows and
//! columns within margins, each plate's texts filled from a line of data (typed in or imported from
//! a file) or numbered in turn. For name plates, labels, tags: one design, many plates.
//! Plates that don't fit on the sheet go on more sheets.

use crate::geom;
use crate::i18n::tr;
use crate::project::Vector;
use crate::ui::app::*;

mod plates_form;
mod window;

pub(crate) use plates_form::PlatesForm;

impl App {
    /// Lays the plates out and fills their texts, or says why it can't.
    pub(crate) fn make_plates(&mut self, f: &PlatesForm) -> Result<(), String> {
        let template: Vec<Vector> = self.work.chosen_vectors().cloned().collect();
        let Some(plates) = f.plates.prepare(&self.work.doc, &template)? else { return Ok(()) };
        self.work.checkpoint();
        let count = plates.count;
        self.work.selection.shapes = plates.add_to(&mut self.work.doc);
        self.work.notices.status = tn!(count, "{} plate made.", "{} plates made.", count);
        self.machining.note_changed_shapes(&mut self.work, &self.drawing);
        Ok(())
    }
}

impl ShapeWindows {
    pub(in crate::ui) fn open_plates(&mut self, work: &mut Work) {
        if work.selection.shapes.is_empty() {
            work.notices.status = tr("Select the design of one plate first.").into();
            return;
        }
        self.plates = Some(PlatesForm::new(work.chosen_vectors()));
    }
}

/// The size of the design chosen: the plate.
fn plate_size(work: &Work) -> [f64; 2] {
    let template: Vec<&Vector> = work.chosen_vectors().collect();
    geom::bbox(template.iter().flat_map(|v| v.paths.iter())).map_or([0.0; 2], |(lo, hi)| [hi[0] - lo[0], hi[1] - lo[1]])
}
