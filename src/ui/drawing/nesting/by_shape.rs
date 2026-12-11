//! Nesting by true shape.

use super::boxes::fills_room;
use super::company::Company;
use super::NestJob;
use crate::cam::nest::{self, turned, Shape, ShapeLaid};
use crate::geom::Path;
use crate::ui::app::App;

impl App {
    /// The parts as nesting by shape takes them: each one's closed outlines, whether it may turn, and
    /// whether it fills the room left.
    fn nest_shapes(&self, parts: &[Vec<u64>], fill: &[u64], company: &Company) -> Vec<Shape> {
        let shape = |ids: &Vec<u64>| {
            let outlines: Vec<Path> = self
                .doc
                .vectors
                .iter()
                .filter(|v| ids.contains(&v.id))
                .flat_map(|v| v.paths.iter().filter(|p| p.closed && p.pts.len() > 2).cloned())
                .collect();
            Shape { outlines, may_turn: self.may_turn(ids, company), fills: fills_room(fill, ids) }
        };
        parts.iter().map(shape).collect()
    }

    /// Puts a part down at each of its places, the first for itself and the others for copies of
    /// it, turned and mirrored as each place says. Says where each went: its shapes and its sheet.
    fn put_by_shape(&mut self, ids: &[u64], laid: &ShapeLaid, company: &mut Company) -> Vec<(Vec<u64>, usize)> {
        let mut landed = Vec::new();
        let centre = laid.centre;
        // The copies first, while the part is still as it was.
        for (k, place) in laid.places.iter().enumerate().rev() {
            let ids = if k > 0 { self.copy_part(ids, company) } else { ids.to_vec() };
            // Turn and mirror the part as chosen, then move it into place.
            let sc = place.turn.to_radians().sin_cos();
            let flip = place.flip;
            if flip || place.turn != 0.0 {
                self.turn_part(&ids, company, |p| turned(p, centre, flip, sc));
            }
            self.shift_part(&ids, company, place.shift[0], place.shift[1]);
            landed.push((ids, place.sheet));
        }
        landed
    }

    /// Nests by true shape (see `nest::by_shape`): the parts go where it says, a part with no room
    /// left on a new sheet (or, in an outline, it stays where it was).
    pub(super) fn nest_by_shape(&mut self, parts: Vec<Vec<u64>>, job: &NestJob, company: &mut Company) {
        let shapes = self.nest_shapes(&parts, job.fill, company);
        let found = nest::by_shape(&shapes, &job.space.room, job.outline, &job.set);
        let mut landed: Vec<(Vec<u64>, usize)> = Vec::new();
        for laid in &found.laid {
            landed.extend(self.put_by_shape(&parts[laid.part], laid, company));
        }
        self.put_on_sheets(&landed, job.space, company);
        let (placed, left, used) = (landed.len(), found.left_out, found.sheets);
        self.status = if left > 0 {
            let placed = tn!(placed, "Nested {placed} part by shape.", "Nested {placed} parts by shape.");
            format!("{placed} {}", tn!(left, "{left} part didn't fit.", "{left} parts didn't fit."))
        } else if used > 1 {
            tn!(placed, "Nested {placed} part by shape on {used} sheets.", "Nested {placed} parts by shape on {used} sheets.")
        } else {
            tn!(placed, "Nested {placed} part by shape.", "Nested {placed} parts by shape.")
        };
    }
}
