//! Nesting: laying the chosen parts out on the sheet, or in an outline, with the least waste.

use crate::base::i18n::tr;
use crate::cam::nest::{sort_tallest_first, Settings, Sheet};
use crate::geometry::geom::Path;
use crate::project::shapes::Block;
use crate::project::{Doc, Vector};
use company::Company;
use sheets::Space;

mod boxes;
mod by_shape;
mod company;
mod nest_parts;
mod sheets;
mod where_to;

pub use nest_parts::NestParts;
pub use where_to::{OnSheet, Where};

/// How to nest.
pub struct NestPlan {
    pub set: Settings,
    pub place: Where,
    /// By the parts' true shape, instead of by their boxes.
    pub by_shape: bool,
    /// Each part may turn.
    pub turn: bool,
}

/// What a nesting run is told besides the parts: the sheet, the outline to nest in when one was
/// chosen, what fills the room left, and the form's settings.
struct NestJob<'a> {
    space: &'a Space,
    outline: Option<&'a Path>,
    fill: &'a [u64],
    set: Settings,
}

/// A nesting of the shapes chosen, under way.
pub struct Nesting<'a> {
    doc: &'a mut Doc,
    /// The shapes chosen, in the order they were, the copies made along the way among them.
    pub selected: Vec<u64>,
    /// Pieces are left aside: each shape is a part.
    alone: bool,
    company: Company,
    /// 3D shapes went along with their parts.
    pub model_changed: bool,
    /// The sheet that was filled, when it wasn't an outline.
    pub filled: Option<usize>,
}

impl<'a> Nesting<'a> {
    pub fn new(doc: &'a mut Doc, selected: Vec<u64>, alone: bool) -> Self {
        Nesting { doc, selected, alone, company: Company::default(), model_changed: false, filled: None }
    }

    /// The outline to fill, the last of these shapes chosen: its id and its first closed path, or
    /// why it can't be nested in.
    pub fn outline_among(items: &[Vector]) -> Result<(u64, Path), &'static str> {
        // A boundary with an open line in it is refused (string 1086).
        if items.last().is_some_and(|v| v.paths.iter().any(|p| !p.closed)) {
            return Err(tr("Invalid boundary for nesting: the boundary contains open lines."));
        }
        match items.last().and_then(|v| v.paths.iter().find(|p| p.closed).cloned().map(|p| (v.id, p))) {
            Some(b) if items.len() > 1 => Ok(b),
            _ => Err(tr("Select the parts, then the closed outline to nest them in, last.")),
        }
    }

    /// Lays the chosen parts out in rows from the chosen corner. Parts that don't fit go onto
    /// new sheets after the others, laid out the same way: a sheet is offered to the nester up to
    /// 999 times, then each part moves to the sheet it landed on and the sheets that are needed
    /// are made. What to say about it, if anything.
    pub fn run(&mut self, plan: &NestPlan, boundary: Option<(u64, Path)>) -> Option<String> {
        let bid = boundary.as_ref().map(|b| b.0);
        // What fills the room left; asked for once.
        let fill: Vec<u64> = self.selected.iter().copied().filter(|id| self.doc.nest_fill.remove(id) && Some(*id) != bid).collect();
        let parts: Vec<Vector> = self.chosen().into_iter().filter(|v| Some(v.id) != bid).collect();
        if !parts.iter().any(|v| v.paths.iter().any(|p| p.closed && p.pts.len() > 2)) {
            return Some(tr("No suitable parts to nest are selected").into());
        }
        if plan.place.along {
            self.company = Company::of_parts(self.doc, &self.blocks(&parts));
        }
        self.make_nest_copies(bid);
        // An outline chosen to nest in is on the sheet showing.
        let space = self.nest_sheet(plan.place, bid);
        let items = self.nest_items(plan, bid, &space);
        let mut sized = self.nest_blocks(&items);
        if sized.is_empty() {
            return Some(tr("No suitable parts to nest are selected").into());
        }
        let job = NestJob { space: &space, outline: boundary.as_ref().map(|b| &b.1), fill: &fill, set: plan.set };
        if plan.by_shape {
            let parts: Vec<Vec<u64>> = sized.into_iter().map(|b| b.ids).collect();
            return Some(self.nest_by_shape(parts, &job));
        }
        sort_tallest_first(&mut sized, plan.set.along_x, |b| (b.lo, b.hi));
        let mut guests: Vec<(Vec<u64>, usize)> = Vec::new();
        if plan.set.part_in_part {
            (sized, guests) = self.nest_guests(sized, &job);
        }
        if job.outline.is_some() {
            return self.nest_in_outline(sized, &guests, &job);
        }
        Some(self.nest_in_rows(sized, &guests, &job))
    }

    fn chosen(&self) -> Vec<Vector> {
        self.doc.vectors.in_order(&self.selected)
    }

    fn blocks(&self, items: &[Vector]) -> Vec<Block> {
        self.doc.vectors.blocks(items, None, self.alone)
    }

    /// The sheet to nest on: the one showing for an outline chosen to nest in, else the form's.
    fn nest_sheet(&mut self, place: Where, boundary: Option<u64>) -> Space {
        if boundary.is_some() {
            let job = &self.doc.job;
            Space { sheet: self.doc.active_sheet as usize, room: Sheet { w: job.width, h: job.height, there: Vec::new() } }
        } else {
            let chosen: Vec<Vector> = self.chosen();
            let parts: Vec<u64> = self.blocks(&chosen).into_iter().flat_map(|b| b.ids).collect();
            self.nest_space(place, &parts)
        }
    }

    /// The shapes to nest, in the order they were chosen, without the outline to nest in, after
    /// the turn each part gets in the rows (when turning is on, and not by shape).
    fn nest_items(&mut self, plan: &NestPlan, boundary: Option<u64>, space: &Space) -> Vec<Vector> {
        let keep_selection = self.selected.clone();
        self.selected.retain(|id| Some(*id) != boundary);
        let items = self.chosen();
        if plan.turn && !plan.by_shape {
            self.turn_parts_to_nest(&items, &plan.set, space);
        }
        let items = self.chosen();
        self.selected = keep_selection;
        items
    }

    /// The parts of these shapes. Only closed outlines make parts (a contour that is closed and
    /// not empty); open lines stay where they are.
    fn nest_blocks(&self, items: &[Vector]) -> Vec<Block> {
        let mut sized = self.blocks(items);
        sized.retain(|b| {
            self.doc.vectors.iter().filter(|v| b.ids.contains(&v.id)).any(|v| v.paths.iter().any(|p| p.closed && p.pts.len() > 2))
        });
        sized
    }
}
