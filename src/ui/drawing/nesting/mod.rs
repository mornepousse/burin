//! The form that nests the chosen parts, and what it would lay out.

use super::edit::arranging::selection_in_click_order;
use crate::cam::nest::{Settings, INCH_PER_MM, RESOLUTION_MM};
use crate::project::nesting::{NestPlan, Nesting};
use crate::project::{Datum, Units};
use crate::ui::app::{DrawingBoard, Model3d, Work, XformForm};

mod preview;

/// The turn step the nest form starts with, 45 degrees, with turning and part in part ticked,
/// before the saved values are read.
pub(crate) const NEST_FORM_STEP: f64 = 45.0;

impl DrawingBoard {
    /// Nests the chosen parts as the form says.
    pub(super) fn nest_selected(&mut self, work: &mut Work, model3d: &mut Model3d, f: &XformForm) {
        let items = selection_in_click_order(work);
        if items.is_empty() {
            return;
        }
        let boundary = match f.into_boundary.then(|| Nesting::outline_among(&items)).transpose() {
            Ok(boundary) => boundary,
            Err(why) => {
                work.notices.status = why.into();
                return;
            }
        };
        work.checkpoint();
        let plan = NestPlan { set: nest_settings(f, nest_resolution(work)), place: f.nest, by_shape: f.by_shape, turn: f.nest_turn };
        let mut nesting = Nesting::new(&mut work.doc, std::mem::take(&mut work.selection.shapes), work.selection.adjust_piece);
        let said = nesting.run(&plan, boundary);
        let (selected, model_changed, filled) = (nesting.selected, nesting.model_changed, nesting.filled);
        work.selection.shapes = selected;
        work.model_dirty |= model_changed;
        if let Some(sheet) = filled {
            self.show_nested(work, model3d, sheet);
        }
        if let Some(said) = said {
            work.notices.status = said;
        }
    }

    /// Shows the sheet that was filled, what's on it staying chosen.
    fn show_nested(&mut self, work: &mut Work, model3d: &mut Model3d, sheet: usize) {
        if sheet != work.doc.active_sheet as usize {
            let chosen = std::mem::take(&mut work.selection.shapes);
            self.show_sheet(work, model3d, sheet);
            let here: Vec<u64> = work.doc.vectors.iter().filter(|v| v.sheet as usize == sheet).map(|v| v.id).collect();
            work.selection.shapes = chosen.into_iter().filter(|id| here.contains(id)).collect();
        }
        work.dirty = true;
    }
}

/// The nester's resolution, in the job's units.
fn nest_resolution(work: &Work) -> f64 {
    if work.doc.job.units == Units::Mm {
        RESOLUTION_MM
    } else {
        RESOLUTION_MM * INCH_PER_MM
    }
}

/// A nesting setting as the form reads it back: anything at or below 0 becomes 0.
pub(crate) fn nest_value(v: f64) -> f64 {
    if v > 0.0 {
        v
    } else {
        0.0
    }
}

/// The corner of the sheet nesting starts in, from the form's anchor: whether it is a right one,
/// and whether a top one.
fn start_corner(anchor: Datum) -> (bool, bool) {
    match anchor {
        Datum::BottomRight => (true, false),
        Datum::TopLeft => (false, true),
        Datum::TopRight => (true, true),
        _ => (false, false),
    }
}

/// The form's settings as the nester takes them, with its `resolution`.
fn nest_settings(f: &XformForm, resolution: f64) -> Settings {
    let (from_right, from_top) = start_corner(f.anchor);
    Settings {
        border: nest_value(f.border),
        clear: nest_value(f.tool_dia) + nest_value(f.clearance),
        from_right,
        from_top,
        along_x: f.along_x,
        turn_step: if f.nest_turn { nest_value(f.nest_step) } else { 0.0 },
        mirror: f.nest_mirror,
        part_in_part: f.part_in_part,
        resolution,
    }
}
