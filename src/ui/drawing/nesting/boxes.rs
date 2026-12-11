//! Nesting by the parts' boxes: in rows, part in part, and in a chosen outline.

use super::company::Company;
use super::sheets::Space;
use super::NestJob;
use crate::cam::nest::{self, BoxPart, Settings};
use crate::geom::{Path, P};
use crate::project::Vector;
use crate::ui::app::App;
use crate::ui::drawing::edit::Block;

impl App {
    /// Turns each part, in steps of the form's angle, to the turn that makes its row shallowest
    /// while it still fits across the sheet (see `nest::row_turn`).
    pub(super) fn turn_parts_to_nest(&mut self, items: &[Vector], set: &Settings, space: &Space, company: &Company) {
        for Block { ids, lo, hi } in self.blocks(items, None) {
            // Open lines are never parts, so they aren't turned either.
            if !self.doc.vectors.iter().filter(|v| ids.contains(&v.id)).any(|v| v.paths.iter().any(|p| p.closed && p.pts.len() > 2)) {
                continue;
            }
            if !self.may_turn(&ids, company) {
                continue;
            }
            let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
            let pts: Vec<P> = self
                .doc
                .vectors
                .iter()
                .filter(|v| ids.contains(&v.id))
                .flat_map(|v| v.paths.iter().flat_map(|p| p.pts.iter().copied()))
                .collect();
            let Some(a) = nest::row_turn(&pts, c, &space.room, set) else { continue };
            let (s, k) = a.to_radians().sin_cos();
            self.turn_part(&ids, company, |p| {
                let (x, y) = (p[0] - c[0], p[1] - c[1]);
                [c[0] + x * k - y * s, c[1] + x * s + y * k]
            });
        }
    }

    /// The closed outlines of a part inside its biggest: its holes.
    fn holes_of(&self, ids: &[u64]) -> Vec<Path> {
        let closed: Vec<Path> =
            self.doc.vectors.iter().filter(|v| ids.contains(&v.id)).flat_map(|v| v.paths.iter().filter(|p| p.closed).cloned()).collect();
        nest::holes_among(closed)
    }

    /// Part in part (see `nest::in_holes`): smaller parts go into the holes of bigger ones first,
    /// where they stay as their host moves. Gives the parts left to lay out, tallest first, and
    /// the guests, each with the place of its host among them.
    pub(super) fn nest_guests(&mut self, sized: Vec<Block>, job: &NestJob, company: &Company) -> (Vec<Block>, Vec<(Vec<u64>, usize)>) {
        let holes: Vec<Vec<Path>> = sized.iter().map(|b| self.holes_of(&b.ids)).collect();
        let found = nest::in_holes(&box_parts(&sized, job.fill), &holes, &job.set);
        let mut guests: Vec<(Vec<u64>, usize)> = Vec::new();
        for guest in &found.guests {
            let Block { ids, lo, .. } = &sized[guest.part];
            self.shift_part(ids, company, guest.at[0] - lo[0], guest.at[1] - lo[1]);
            guests.push((ids.clone(), guest.host));
        }
        let mut sized: Vec<Option<Block>> = sized.into_iter().map(Some).collect();
        let kept = found.order.iter().filter_map(|i| sized[*i].take()).collect();
        (kept, guests)
    }

    /// Lays the parts out in rows from the chosen corner, around what's on the sheet already (see
    /// `nest::in_rows`). Those with no room go on new sheets, which are made once all are placed.
    pub(super) fn nest_in_rows(&mut self, sized: Vec<Block>, guests: &[(Vec<u64>, usize)], job: &NestJob, company: &mut Company) {
        let found = nest::in_rows(&box_parts(&sized, job.fill), &job.space.room, &job.set);
        let mut placed = 0;
        let mut landed: Vec<(Vec<u64>, usize)> = Vec::new();
        for (bi, (Block { ids, lo, .. }, laid)) in sized.iter().zip(&found.laid).enumerate() {
            let (dx, dy) = (laid.to[0] - lo[0], laid.to[1] - lo[1]);
            self.shift_part(ids, company, dx, dy);
            if laid.whole {
                placed += 1;
            }
            // The parts in its holes come along, onto its sheet.
            for (gids, _) in guests.iter().filter(|(_, h)| *h == bi) {
                self.shift_part(gids, company, dx, dy);
                placed += 1;
                landed.push((gids.clone(), laid.on));
            }
            landed.push((ids.clone(), laid.on));
        }
        // The room left on the sheets is filled with copies of the parts that ask for it.
        for copy in &found.copies {
            let at = found.laid[copy.part].to;
            let made = self.copy_part(&sized[copy.part].ids, company);
            self.shift_part(&made, company, copy.to[0] - at[0], copy.to[1] - at[1]);
            landed.push((made, copy.sheet));
        }
        placed += found.copies.len();
        let sheets = landed.iter().map(|l| l.1).max().unwrap_or(0) + 1;
        self.put_on_sheets(&landed, job.space, company);
        self.status = if sheets > 1 {
            tn!(placed, "Nested {placed} part on {sheets} sheets.", "Nested {placed} parts on {sheets} sheets.")
        } else if found.over {
            tn!(placed, "Nested {placed} part, but it runs past the sheet.", "Nested {placed} parts, but they run past the sheet.")
        } else {
            tn!(placed, "Nested {placed} part.", "Nested {placed} parts.")
        };
    }

    /// Fills a chosen outline instead of the sheet (see `nest::in_outline`). A copy that fills the
    /// room left starts from where its part was put, with nothing in its holes. Parts that don't
    /// fit stay where they were.
    pub(super) fn nest_in_outline(&mut self, sized: Vec<Block>, guests: &[(Vec<u64>, usize)], job: &NestJob, company: &mut Company) {
        let Some(outline) = job.outline else { return };
        let Some(found) = nest::in_outline(&box_parts(&sized, job.fill), outline, &job.set) else { return };
        let (mut placed, mut left) = (0, 0);
        for (i, places) in found {
            let Block { ids, lo, .. } = &sized[i];
            for (count, p) in places.iter().enumerate() {
                let ids = if count > 0 { self.copy_part(ids, company) } else { ids.clone() };
                let from = if count > 0 { places[0] } else { *lo };
                let (dx, dy) = (p[0] - from[0], p[1] - from[1]);
                self.shift_part(&ids, company, dx, dy);
                if count == 0 {
                    for (gids, _) in guests.iter().filter(|(_, h)| *h == i) {
                        self.shift_part(gids, company, dx, dy);
                        placed += 1;
                    }
                }
                placed += 1;
            }
            if places.is_empty() {
                left += 1;
            }
        }
        self.status = if left > 0 {
            let placed = tn!(placed, "Nested {placed} part in the outline.", "Nested {placed} parts in the outline.");
            format!("{placed} {}", tn!(left, "{left} part didn't fit.", "{left} parts didn't fit."))
        } else {
            tn!(placed, "Nested {placed} part in the outline.", "Nested {placed} parts in the outline.")
        };
    }
}

/// Whether a part is one that fills the room left, the ones in `fill`.
pub(super) fn fills_room(fill: &[u64], ids: &[u64]) -> bool {
    ids.iter().any(|id| fill.contains(id))
}

/// The parts as the nester takes them by their boxes, those in `fill` filling the room left.
fn box_parts(sized: &[Block], fill: &[u64]) -> Vec<BoxPart> {
    sized.iter().map(|b| BoxPart { lo: b.lo, hi: b.hi, fills: fills_room(fill, &b.ids) }).collect()
}
