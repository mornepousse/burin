//! The pieces of a box whose walls stand round a polygon: a floor with a slot for every wall, the walls with a tab
//! at the foot that goes through their slot, and when the box is closed a top the same as the floor.
//!
//! Every wall is a flat board, square to its own plate: its tab, like the slot it goes in, is a rectangle drawn along
//! the wall, so nothing is cut at a slant. The walls touch only at their inside corners (see [`Footprint`]).

use super::footprint::Footprint;
use crate::makers::storage::slot::with_cuts;
use crate::makers::storage::tabbed::{Side, Tabbed};
use crate::makers::{Common, MakerProblem, Piece};

/// Whether the box has a top, in the order of the choice: worded so as not to be the verbs "Open" and "Close".
pub(super) const TOPS: &[&str] = &["Open top", "Closed top"];
/// The place of the closed top in [`TOPS`].
pub(super) const CLOSED: usize = 1;
/// How far from the end of a wall its tab starts, at least, in cutters: the web of wood left between the slots of
/// two walls is then never narrower than a cutter, even at the sharpest corner (a triangle's).
const TAB_MARGIN_CUTTERS: f64 = 1.0;
/// How much wood is left between a slot and the edge of the plate, in cutters.
const RIM_CUTTERS: f64 = 1.0;
/// How near two lengths must be to be the same, in mm.
const SAME_LENGTH: f64 = 1e-6;

/// The walls of a polygon box: its footprint, how tall the walls are, and whether it has a top.
pub(super) struct PolygonWalls {
    footprint: Footprint,
    height: f64,
    closed: bool,
    common: Common,
}

impl PolygonWalls {
    /// The walls round `footprint`, each `height` mm tall, with a top plate when `closed`.
    pub(super) fn new(footprint: &Footprint, height: f64, closed: bool, common: &Common) -> PolygonWalls {
        PolygonWalls { footprint: footprint.clone(), height, closed, common: *common }
    }

    /// How far from the end of a wall its tab starts, in mm: half a board, or a cutter when that is more.
    fn margin(&self) -> f64 {
        (self.common.thickness() / 2.0).max(TAB_MARGIN_CUTTERS * self.common.cutter())
    }

    /// How far the plates stand out beyond the walls, in mm: wood a cutter wide round the slots.
    fn rim(&self) -> f64 {
        RIM_CUTTERS * self.common.cutter() + self.common.play()
    }

    /// Where the tab of side `i` goes along it, from and to, in mm from its first corner.
    pub(super) fn tab(&self, i: usize) -> [f64; 2] {
        let margin = self.margin();
        [margin, self.footprint.length(i) - margin]
    }

    /// The floor, the top when there is one, and the walls: the sides that are the same length make one wall, made
    /// as many times, and `names` give one name to each different length, longest first.
    pub(super) fn pieces(&self, names: &[&'static str]) -> Result<Vec<Piece>, MakerProblem> {
        self.fit()?;
        let lengths = self.wall_lengths();
        if lengths.len() > names.len() {
            return Err(MakerProblem::NoRoom { what: "The walls are not the lengths the model expects" });
        }
        // The top is the floor again: the same slots, as every wall has a tab at each end.
        let mut pieces = vec![if self.closed { self.plate("Floor and Top").copies(2) } else { self.plate("Floor") }];
        for ((length, count), name) in lengths.into_iter().zip(names) {
            pieces.push(self.wall(name, length).copies(count));
        }
        Ok(pieces)
    }

    /// Refuses walls too short for a tab the cutter can cut, with wood each side of it.
    fn fit(&self) -> Result<(), MakerProblem> {
        let t = self.common.thickness();
        if t.is_nan() || t <= 0.0 {
            return Err(MakerProblem::NoRoom { what: "The board needs a thickness" });
        }
        for i in 0..self.footprint.sides() {
            let [from, to] = self.tab(i);
            if to - from < self.common.cutter() {
                return Err(MakerProblem::NoRoom { what: "A wall is too short for its tab" });
            }
        }
        Ok(())
    }

    /// The different lengths of the walls, longest first, and how many walls have each.
    fn wall_lengths(&self) -> Vec<(f64, usize)> {
        let mut found: Vec<(f64, usize)> = Vec::new();
        for i in 0..self.footprint.sides() {
            let length = self.footprint.length(i);
            match found.iter_mut().find(|(known, _)| (known - length).abs() < SAME_LENGTH) {
                Some((_, count)) => *count += 1,
                None => found.push((length, 1)),
            }
        }
        found.sort_by(|a, b| b.0.total_cmp(&a.0));
        found
    }

    /// The floor or the top: the polygon grown to leave wood round the slots, with a slot for the tab of every wall.
    fn plate(&self, name: &'static str) -> Piece {
        let t = self.common.thickness();
        let moved = self.footprint.moved_to_origin(t + self.rim());
        let outline = moved.grown(t + self.rim());
        let play = self.common.play();
        let across = [-play / 2.0, t + play / 2.0];
        let slots = (0..moved.sides()).map(|i| {
            let [from, to] = self.tab(i);
            let relief = self.common.relief();
            crate::boxes::outline::finished(&moved.band(i, [from - play / 2.0, to + play / 2.0], across), relief)
        });
        let slots: Vec<_> = slots.collect();
        with_cuts(slots)(Piece::new(name, outline))
    }

    /// A wall `length` long: a board with a tab at its foot, and one at its head when the box is closed.
    fn wall(&self, name: &'static str, length: f64) -> Piece {
        let t = self.common.thickness();
        let margin = self.margin();
        let mut body = Tabbed::new(length, self.height).tab(Side::Bottom, margin, length - margin, t);
        if self.closed {
            body = body.tab(Side::Top, margin, length - margin, t);
        }
        Piece::new(name, body.outline(self.common.relief()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The French wording of an English text in the file, found once.
    fn french(english: &str) -> String {
        let po = include_str!("../../../../../lang/fr.po");
        let line = format!("msgid \"{english}\"\n");
        let found: Vec<_> = po.match_indices(&line).collect();
        assert_eq!(found.len(), 1, "{english} has one entry");
        let after = &po[found[0].0 + line.len()..];
        let msgstr = after.lines().next().unwrap_or_default();
        msgstr.trim_start_matches("msgstr \"").trim_end_matches('"').to_string()
    }

    #[test]
    fn the_choices_of_the_top_are_worded_as_a_top_not_as_a_verb() {
        assert_eq!(french(TOPS[0]), "Dessus ouvert");
        assert_eq!(french(TOPS[CLOSED]), "Dessus fermé");
    }
}
