//! Nesting: laying the chosen parts out on the sheet, or in an outline, with the least waste.

use crate::cam::nest::{sort_tallest_first, Settings, Sheet, INCH_PER_MM, RESOLUTION_MM};
use crate::geom::Path;
use crate::project::{Datum, Units, Vector};
use crate::ui::app::{App, XformForm};
use crate::ui::drawing::edit::Block;
use company::Company;
use sheets::Space;

mod boxes;
mod by_shape;
mod company;
mod preview;
mod sheets;

/// The turn step the nest form starts with, 45 degrees, with turning and part in part ticked,
/// before the saved values are read.
pub(crate) const NEST_FORM_STEP: f64 = 45.0;

/// What a nesting run is told besides the parts: the sheet, the outline to nest in when one was
/// chosen, what fills the room left, and the form's settings.
struct NestJob<'a> {
    space: &'a Space,
    outline: Option<&'a Path>,
    fill: &'a [u64],
    set: Settings,
}

impl App {
    /// Lays the selected parts out in rows from the chosen corner. Parts that don't fit go onto
    /// new sheets after the others, laid out the same way: a sheet is
    /// offered to the nester up to 999 times, then each part moves to the sheet it landed on and
    /// the sheets that are needed are made.
    pub(super) fn nest_selected(&mut self, f: &XformForm) {
        let items = self.selection_in_click_order();
        if items.is_empty() {
            return;
        }
        let Ok(boundary) = self.nest_boundary(f, &items) else { return };
        self.checkpoint();
        let bid = boundary.as_ref().map(|b| b.0);
        // What fills the room left; asked for once.
        let fill: Vec<u64> = self.selected.iter().copied().filter(|id| self.doc.nest_fill.remove(id) && Some(*id) != bid).collect();
        let parts: Vec<Vector> = items.into_iter().filter(|v| Some(v.id) != bid).collect();
        if !parts.iter().any(|v| v.paths.iter().any(|p| p.closed && p.pts.len() > 2)) {
            self.status = crate::i18n::tr("No suitable parts to nest are selected").into();
            return;
        }
        let mut company = self.nest_company(&self.blocks(&parts, None), f);
        self.make_nest_copies(bid, &mut company);
        // An outline chosen to nest in is on the sheet showing.
        let space = self.nest_sheet(f, bid);
        let set = nest_settings(f, self.nest_resolution());
        let items = self.nest_items(f, &set, bid, &space, &company);
        let mut sized = self.nest_blocks(&items);
        if sized.is_empty() {
            self.status = crate::i18n::tr("No suitable parts to nest are selected").into();
            return;
        }
        let job = NestJob { space: &space, outline: boundary.as_ref().map(|b| &b.1), fill: &fill, set };
        if f.by_shape {
            let parts: Vec<Vec<u64>> = sized.into_iter().map(|b| b.ids).collect();
            self.nest_by_shape(parts, &job, &mut company);
            return;
        }
        sort_tallest_first(&mut sized, f.along_x, |b| (b.lo, b.hi));
        let mut guests: Vec<(Vec<u64>, usize)> = Vec::new();
        if f.part_in_part {
            (sized, guests) = self.nest_guests(sized, &job, &company);
        }
        if job.outline.is_some() {
            self.nest_in_outline(sized, &guests, &job, &mut company);
            return;
        }
        self.nest_in_rows(sized, &guests, &job, &mut company);
    }

    /// With "Last vector is nest boundary", the last shape chosen is the outline to fill: gives its
    /// id and its first closed path. Without the option, there is none. A boundary that can't be
    /// nested in says so in the status and gives `Err`.
    fn nest_boundary(&mut self, f: &XformForm, items: &[Vector]) -> Result<Option<(u64, Path)>, ()> {
        if !f.into_boundary {
            return Ok(None);
        }
        // A boundary with an open line in it is refused (string 1086).
        if items.last().is_some_and(|v| v.paths.iter().any(|p| !p.closed)) {
            self.status = crate::i18n::tr("Invalid boundary for nesting: the boundary contains open lines.").into();
            return Err(());
        }
        match items.last().and_then(|v| v.paths.iter().find(|p| p.closed).cloned().map(|p| (v.id, p))) {
            Some(b) if items.len() > 1 => Ok(Some(b)),
            _ => {
                self.status = crate::i18n::tr("Select the parts, then the closed outline to nest them in, last.").into();
                Err(())
            }
        }
    }

    /// The sheet to nest on: the one showing for an outline chosen to nest in, else the form's.
    fn nest_sheet(&mut self, f: &XformForm, boundary: Option<u64>) -> Space {
        if boundary.is_some() {
            let job = &self.doc.job;
            Space { sheet: self.doc.active_sheet as usize, room: Sheet { w: job.width, h: job.height, there: Vec::new() } }
        } else {
            let chosen: Vec<Vector> = self.selection_in_click_order();
            let parts: Vec<u64> = self.blocks(&chosen, None).into_iter().flat_map(|b| b.ids).collect();
            self.nest_space(f, &parts)
        }
    }

    /// The shapes to nest, in the order they were chosen, without the outline to nest in, after
    /// the turn each part gets in the rows (when turning is on, and not by shape).
    fn nest_items(&mut self, f: &XformForm, set: &Settings, boundary: Option<u64>, space: &Space, company: &Company) -> Vec<Vector> {
        let keep_selection = self.selected.clone();
        self.selected.retain(|id| Some(*id) != boundary);
        let items = self.selection_in_click_order();
        if f.nest_turn && !f.by_shape {
            self.turn_parts_to_nest(&items, set, space, company);
        }
        let items = self.selection_in_click_order();
        self.selected = keep_selection;
        items
    }

    /// The parts of these shapes. Only closed outlines make parts (a contour that is closed and
    /// not empty); open lines stay where they are.
    fn nest_blocks(&self, items: &[Vector]) -> Vec<Block> {
        let mut sized = self.blocks(items, None);
        sized.retain(|b| {
            self.doc.vectors.iter().filter(|v| b.ids.contains(&v.id)).any(|v| v.paths.iter().any(|p| p.closed && p.pts.len() > 2))
        });
        sized
    }

    /// The nester's resolution, in the job's units.
    fn nest_resolution(&self) -> f64 {
        if self.doc.job.units == Units::Mm {
            RESOLUTION_MM
        } else {
            RESOLUTION_MM * INCH_PER_MM
        }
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
